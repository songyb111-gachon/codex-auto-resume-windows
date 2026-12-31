"""CI's Rust-core lanes (gate check 2, seat gate2ci): v0.6.26's own tests, unedited, with the product's Rust core.

DECISIONS.md "When the port may go to dev and main", gate check 2: the existing tests unedited on Rust - the whole standard
suite, and the advanced test files that remain after D8 (maintainer 2026-11-29, Q2) by the advanced proxy (P7 Q3 (c)). rust.yml's
`rust-core` and `rust-proxy` jobs run this, after `cargo build --release --locked` in both workspaces - from v0.6.27-beta.3
as test.yml's suite on dev, main and pull requests (it calls rust.yml; seat gate, the maintainer's T1 of 2026-12-06), where the
Python core's lanes ran until then.

    python -X utf8 tests/rustdiff/rust_lanes.py --lane standard --part 2/6 -v --annotate --outcomes F --seconds F
    python -X utf8 tests/rustdiff/rust_lanes.py --lane advanced --part 2/6 ...   # tests/ with the advanced package beside core
    python -X utf8 tests/rustdiff/rust_lanes.py --lane advanced --files src/advanced/tests/test_advanced_page_standard.py
    python -X utf8 tests/rustdiff/rust_lanes.py --proxy [--part K/N] --report F --seconds F  # the advanced proxy's GREEN files
    python -X utf8 tests/rustdiff/rust_lanes.py --plan [--parts standard=7,advanced=7,proxy=3] [--before]   # the deal, dry
    python -X utf8 tests/rustdiff/rust_lanes.py --refresh-seconds DIR --parts standard=7,advanced=7,proxy=3  # the table
    python -X utf8 tests/rustdiff/rust_lanes.py --estimate-missing [--check]   # new test files' figures, in their commit
    python -X utf8 tests/rustdiff/rust_lanes.py --python-share RUSTDIR --rest RESTDIR --out DIR  # the Python tables' share

* `--lane standard|advanced --part K/N` - scripts/test_parts.py's own run of one part of tests/, as test.yml's Python lanes ran it
  (the same workers, outcomes and annotations; dealt by tests/data/rust_durations.json's seconds on Rust and, for a file
  that table lacks, by the Python lane's: tests/rustdiff/rust_deal.py), with CODEX_AR_CORE=rust
  in every worker's environment, so the shim (tests/rustdiff/shim.py) sends the entry points, the engine, the popup's halves
  and the advanced package to the Rust builds. The advanced lane is test_parts' advanced lane without its second suite: the
  advanced half is the proxy's (`--proxy`), file by file against the reference, which a whole src/advanced/tests run on Rust would
  not be (most of its files drive Python internals, P7-DESIGN 3.1).
* `--files` - the named files alone, through the same workers (a file the proxy does not cover but whose Rust half must be
  seen: test_advanced_page_standard's real-launcher check).
* `--must-run FILE ...` - those files' tests must RUN where the part has them: a skip there fails the lane, and a build one of
  them reads (MUST_RUN) that is not here refuses the run before it starts. `built` names them all. They skip only without a
  cargo build (TEST-EDITS "W-d", "Lanes"); here there is one, so a skip is a broken lane, not a pass. And with or without
  this option a test of ANY file that skips because something is "not built" fails the lane (`unbuilt`): eleven files of
  installer proofs were green for weeks by skipping, since nobody had put them on a list.
* `--proxy [--part K/N]` - tests/rustdiff/advproxy/ledger.py's `--run` over its GREEN files, or part K of N of them dealt by
  what each took (both lanes on the reference's bundled Python, test by test, each having to reach car-adv's advserve),
  with what it prints kept in `--report` and what each file took in `--seconds`, for the run's artifact.
* `--plan` - the deal a run would make, printed, with each part's expected seconds and rust.yml's expected wall (`--before`:
  the deal as it was), and the release run's (`release.yml`: rust.yml called, the rest beside it, then build and
  publish); `--refresh-seconds DIR` - the table refreshed from a finished run's seconds files
  (.github/workflows/rust-durations.yml); `--estimate-missing` - each file a core lane runs that the table lacks gets the
  lane's median, in the commit that adds the file (`--check`: name them and exit 1, write nothing), so test_rust_ci_deal's
  cap is never reached between two refreshes.
* `--release-rest [--part K/N] [--outcomes F] [--seconds F]` - release.yml's `test` job (seat relrust), and from
  v0.6.27-beta.3 test.yml's `rest` on dev, main and pull requests (seat gate): the files of the Python release lane
  (`scripts/test_parts.py --lane release`, what the release ran before the first beta) that no Rust job of rust.yml runs,
  run as that lane ran them - each suite's own environment, the Python core - so the release loses no test it had.
* `--proxy ... --outcomes F` - each GREEN file's test ids on the Rust lane (and the reference's beside them), lane
  `proxy`, for `scripts/test_parts.py --held` (seat gate).
* `--python-share DIR --rest DIR --out DIR` - durations.yml (seat gate, the maintainer's answer of 2026-12-07): of a tests run's
  rust-core parts, the files every test of which reached no Rust (their reach PYTHON or CORE-INDEPENDENT), and the release
  lane's rest, as scripts/test_parts.py --seconds files for the standard and advanced lanes' Python tables
  (rust_deal.python_share). A file that reached Rust is never handed on: its Rust seconds stay in rust_durations.json alone.
* `--inventory [--markdown]` - every file of that lane and the Rust job that runs it, or why none does
  (--markdown: as a table to paste).
* `--reach FILE` (with `--lane`, `--files` or `--proxy`; rust.yml names it by CODEX_AR_REACH in each step's environment) -
  Stage 0 of the Rust-centred tests (tests/rustdiff/reach.py): every worker runs under the reach recorder, and FILE gets
  what each test id of the run reached - the Rust core's calls, the product's Python functions - and its class (RUST, MIXED,
  PYTHON, CORE-INDEPENDENT, SKIPPED). The proxy records its Rust lane only (the reference lane is all Python by design).
  Without it nothing changes: the same workers, the same command lines, the same environment.

Nothing here edits a test or tests/data/durations.json: test_parts' functions are called as they are, and only the lane's table
of suites and the seconds it deals by are the ones named above. Not a test module (no `test_` prefix).
"""
from __future__ import annotations

import argparse
import functools
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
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
# The files whose tests skip, or whose check is left out, only where a cargo build is missing (rust.yml passes them to
# --must-run), and the builds each reads. test_advanced_page_standard reads the real MCP launcher only when it is there (a
# test that passes without it); every other one skips.
_STANDARD, _ADVANCED = "src/rust/target/release/", "src/advanced/rust/target/release/"
# What tests/test_rust_install.py asks for before it installs anything, and every file that installs through it.
_INSTALLS = (*(folder + name for folder in (_STANDARD, _ADVANCED)
               for name in ("codex-auto-resume.exe", "codex-auto-resume-setup.exe", "car_core.dll")),
             _STANDARD + "python.exe", _STANDARD + "pythonw.exe", _STANDARD + "car-core-proof.exe",
             _STANDARD + "examples/probe.exe")
MUST_RUN = {
    "tests/test_hook_launcher.py": (_ADVANCED + "codex-auto-resume-hook.exe",),
    "src/advanced/tests/test_advanced_page_standard.py": (_STANDARD + "codex-auto-resume-mcp.exe",),
    **{"tests/test_%s.py" % name: _INSTALLS for name in (
        "bughunt_install", "installer_blocked_program", "rev_install", "revb2_review", "review9_install", "rust_install",
        "rust_install_undo_state", "rust_oldproof", "rust_oldup", "rust_updown", "setup_answers")},
    # The proof cores: the real cores with a registry that is a scratch hive, each in a target folder of its own.
    "tests/test_rust_edition_left.py": (*_INSTALLS, "src/advanced/rust/target/proofreg/release/codex-auto-resume.exe"),
    "tests/test_rust_instfix.py": (*_INSTALLS, _STANDARD + "codex-auto-resume-link.exe", _STANDARD + "examples/standin_host.exe",
                                   _STANDARD + "examples/standin_console.exe",
                                   "src/rust/target/proofreg/release/codex-auto-resume.exe"),
    "tests/test_rust_compat_refresh.py": (*_INSTALLS, _STANDARD + "codex-auto-resume-link.exe",
                                          _ADVANCED + "codex-auto-resume-measure.exe"),
    "tests/test_rust_proxy_harness.py": (_STANDARD + "car-core-stub.exe", _ADVANCED + "examples/car-core-stub.exe"),
    "tests/test_rust_version_resources.py": (*_INSTALLS, *(_STANDARD + "codex-auto-resume-%s.exe" % name for name in ("mcp", "link")),
                                             *(_ADVANCED + "codex-auto-resume-%s.exe" % name for name in ("hook", "measure"))),
    "tests/test_core_ledger.py": (_STANDARD + "car-harness.exe",),
    "tests/test_rust_launcher_twins.py": (_STANDARD + "codex-auto-resume-mcp.exe",),
    "tests/test_rust_stub_machine.py": (_STANDARD + "car-core-stub.exe",),
}
BUILT = "built"         # --must-run's word for all of them
# What a test says when it skips for want of a build, and the two that may: (its file, what it says, why it is no hole). Both
# are run by rust.yml's package job, where cargo builds the programs and packs them (tests/test_rust_lanes.py holds it).
NOT_BUILT = re.compile(r"\bnot built\b|\bbuilt no\b", re.I)
IN_PACKAGE = (
    ("tests/test_rust_release.py", re.compile(r"not built here: CodexAutoResume(-Advanced)?-Setup-v[\w.-]+\.exe")),
    ("tests/test_launcher_provenance.py", re.compile(r".* was not built by cargo in this checkout \(no [\w-]+\.d\)")))


def _load(name: str, path: Path):
    found = sys.modules.get(name)
    if found is not None:
        return found
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


deal = _load("rustdiff_rust_deal", HERE / "rust_deal.py")


def parts_module():
    # A copy of its own: the lane table is changed in it (run_lane), never in a test_parts another module loaded; and its
    # seconds are the Rust table's (rust_deal.py), never the Python lanes' alone.
    return deal.parts_module()


def surface_probe() -> Path:
    """The program that draws for the old tray tests, there before any of them starts (surfacehost.py)."""
    return _load("rustdiff_surfacehost", HERE / "surfacehost.py").executable()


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
        mine = {key: word for key, word in outcomes.items() if parts_module().module_of(key) == module_of(path)}
        skipped = sorted(key for key, word in mine.items() if word == "skip")
        if not mine:
            found.append("%s: no test of it ran" % path)
        elif skipped:
            found.append("%s: %d of its %d tests skipped (%s)" % (path, len(skipped), len(mine), ", ".join(skipped[:4])))
    return found


def missing(must: list) -> list:
    """The builds the must-run files read that are not here: a run without them would pass by skipping."""
    return ["%s needs %s, which is not built (cargo build --release --locked in its workspace; an example or a proof core as "
            "rust.yml's `builds` builds it)" % (path, build)
            for path in must for build in MUST_RUN.get(path, ()) if not (ROOT / build).is_file()]


def unbuilt(document: dict) -> list:
    """The tests that skipped because something is not built, whatever their file: said green, a hole nobody sees."""
    found = {}
    for key, reason in sorted((document.get("skips") or {}).items()):
        path = "tests/%s.py" % parts_module().module_of(key)
        if NOT_BUILT.search(reason) and not any(path == name and said.fullmatch(reason) for name, said in IN_PACKAGE):
            found.setdefault((path, reason), []).append(key)
    return ["%s: %d skipped, and here nothing may be missing: %s (%s)" % (path, len(keys), reason, ", ".join(keys[:4]))
            for (path, reason), keys in found.items()]


# --- the reach (Stage 0 of the Rust-centred tests, tests/rustdiff/reach.py) ---------------------------------------------

REACH = HERE / "reach.py"


def reach_module():
    return _load("rustdiff_reach", REACH)


def reach_argv(parts, out, suite: str, names: list, verbose: bool, report: str) -> list:
    """The reach worker's command line: reach.py, which runs test_parts' own worker - this argv after `--` is the one
    test_parts' run_worker starts, word for word - as __main__ under the recorder, its reach into `out`."""
    own = [str(Path(parts.__file__).resolve()), "--worker", suite, "--report", report]
    own += (["-v"] if verbose else []) + list(names)
    return [parts.interpreter(), str(REACH), "--worker", str(out), "--"] + own


def reach_worker(parts, scratch: Path, kept: list):
    """test_parts' run_worker with its child under the recorder: the same environment, output and record; each worker's
    reach file is kept in `kept`."""
    def run(suite: str, names: list, env: dict, verbose: bool):
        handle, report = tempfile.mkstemp(prefix="test-parts-", suffix=".json")
        os.close(handle)
        out = Path(scratch) / ("worker-%d.json" % len(kept))
        try:
            environment = dict(os.environ)
            environment.update(env)
            child = subprocess.Popen(reach_argv(parts, out, suite, names, verbose, report), cwd=str(ROOT),
                                     env=environment, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, creationflags=parts.NO_WINDOW)
            captured = bytearray()
            with child.stdout:
                for chunk in iter(lambda: child.stdout.read1(65536), b""):
                    parts.write_out(chunk)
                    captured += chunk
            code = child.wait()
            try:
                record = json.loads(Path(report).read_text(encoding="utf-8"))
            except (OSError, ValueError):
                record = {}
            kept.append(out)
            return code, bytes(captured), record
        finally:
            try:
                os.remove(report)
            except OSError:
                pass
    return run


def write_reach(path: str, kept: list, outcomes: dict, lane: str, part, names: list) -> None:
    """The part's reach document (reach.part_document) from its workers' files, beside its outcomes."""
    reach = reach_module()
    workers = []
    for each in kept:
        try:
            workers.append(json.loads(Path(each).read_text(encoding="utf-8")))
        except (OSError, ValueError):
            workers.append({"records": {}})
    document = reach.part_document(workers, outcomes, lane, "%d/%d" % part if part else None, names)
    document["workers"] = len(kept)
    document["unreported"] = sum(1 for each in kept if not Path(each).is_file())
    reach.write_part(path, document)
    parts_module().say("reach %s: %s" % (lane, ", ".join("%s %d" % (kind, number)
                                                          for kind, number in document["counts"].items())))


def run_lane(lane: str, part, extra: list, outcomes: str | None, must: list, reach: str | None = None) -> int:
    """test_parts' main for one part of the lane's suites, with ENVIRONMENT; then the must-run checks. With `reach`, each
    worker under the reach recorder and the part's reach written there."""
    parts = parts_module()
    parts.LANES = dict(parts.LANES, **{lane: suites(lane)})
    os.environ.update(ENVIRONMENT)
    with tempfile.TemporaryDirectory(prefix="car-rust-lane-") as scratch:
        record = outcomes or os.path.join(scratch, "outcomes.json")
        argv = ["--lane", lane, "--outcomes", record] + (["--part", "%d/%d" % part] if part else []) + extra
        kept, original = [], parts.run_part
        if reach:
            parts.run_part = functools.partial(original, worker=reach_worker(parts, Path(scratch), kept))
        try:
            code = parts.main(argv)
        finally:
            parts.run_part = original
        try:
            document = json.loads(Path(record).read_text(encoding="utf-8"))
        except (OSError, ValueError):
            document = {}
        if reach:
            write_reach(reach, kept, document.get("outcomes") or {}, lane, part,
                        document.get("files") or files(lane))
    if not part:
        document.setdefault("files", files(lane))
    for line in unrun(document, must) + unbuilt(document):
        parts.say("::error title=rust lane %s::%s" % (lane, line))
        code = code or 1
    return code


def run_files(lane: str, names: list, outcomes: str | None, verbose: bool, must: list, reach: str | None = None) -> int:
    """The named files alone, each suite in one of test_parts' workers, with the lane's environment for that suite. With
    `reach`, each worker under the reach recorder and the run's reach written there."""
    parts = parts_module()
    os.environ.update(ENVIRONMENT)
    environment = {"tests": parts.STANDARD if lane == "standard" else parts.ADVANCED, "src/advanced/tests": parts.ADVANCED}
    merged = {"outcomes": {}, "skips": {}, "seconds": {}, "counts": {}, "ok": True, "files": list(names)}
    scratch = tempfile.TemporaryDirectory(prefix="car-rust-files-") if reach else None
    kept = []
    worker = reach_worker(parts, Path(scratch.name), kept) if reach else parts.run_worker
    for suite in ("tests", "src/advanced/tests"):
        mine = [name.split("/")[-1] for name in names if name.rsplit("/", 1)[0] == suite]
        if not mine:
            continue
        known = set(parts.suite_files(suite))
        for name in mine:
            if name not in known:
                raise SystemExit("%s/%s is not a test file of %s" % (suite, name, suite))
        code, _, record = worker(suite, mine, environment[suite], verbose)
        merged["ok"] = merged["ok"] and code == 0 and record.get("ok") is True
        merged["outcomes"].update(record.get("outcomes", {}))
        merged["skips"].update(record.get("skips", {}))
        merged["seconds"].update(record.get("seconds", {}))
        for name, value in record.get("counts", {}).items():
            merged["counts"][name] = merged["counts"].get(name, 0) + value
    if outcomes:
        parts.write_outcomes(outcomes, lane, 1, merged)
    if reach:
        write_reach(reach, kept, merged["outcomes"], lane, None, list(names))
        scratch.cleanup()
    code = 0 if merged["ok"] and merged["counts"].get("run") else 1
    for line in unrun(merged, must) + unbuilt(merged):
        parts.say("::error title=rust lane %s::%s" % (lane, line))
        code = 1
    parts.say("files %s: %s" % (", ".join(names), "OK" if code == 0 else "FAILED"))
    return code


# --- the release run (seat relrust) ----------------------------------------------------------------------------------
# From the v0.6.27 first beta release.yml's test gate is rust.yml (maintainer, 2026-12-04, DECISIONS.md "첫베타"), and its `test`
# job keeps what those jobs do not run of the Python release lane: computed here from what they run, never listed by hand.

# The files rust.yml's proxy job runs besides the GREEN ones: its step "The advanced window test that reads the real MCP
# launcher" (`--lane advanced --files ...`), in its last part. tests/test_rust_lanes.py holds the step to this.
FILES_STEP = ("src/advanced/tests/test_advanced_page_standard.py",)
# Of the release lane's files no Rust job runs, those that test only the Python reference, each with what it tests. Every
# one still runs in release.yml's `test` job (a file may leave only when the main session decides it; when unsure it
# stays): this says only which of them a later decision could take out. A file not named is core-independent - the C#
# window, the build and repository tooling, the pictures - or not yet classified, and must run.
REFERENCE_ONLY = {
    "test_advanced_capability_pairs.py": "two advanced capabilities armed together on the Python runtime (expectedFailure "
                                         "findings of the v0.6.17 audit); car-adv's own pairs are not reached",
    "test_advanced_manual_switch.py": "the Python manual switch's bridge command; waits for a product seam "
                                      "(ledger RUN_WAITS)",
    "test_advanced_report_github.py": "the Python GhSession's job and processes; waits for a product seam "
                                      "(ledger RUN_WAITS)",
}
# The reference-only files the release no longer runs (seat t8; DECISIONS.md T8 "the 8 reference-only advanced files kept
# until the final, then retired with dated entries", the maintainer's "yes" of 2026-12-06, brought into beta.8 by the
# maintainer's answer of 2026-12-14 ~00:55 KST, "메모리 수정과 제품 코드를 안 바꾸는 항목만 넣자"): file -> its dated entry, the
# date, the decision and the reason. Only a file whose subject the shipped Rust product does not have leaves: the file stays
# in the tree unedited and still runs in python-lanes.yml's weekly advanced lane on the Python reference (src/ and
# src/advanced/src stay the reference, T9); release.yml's `test` and test.yml's `rest` (dev's tree and main's) no longer run
# it, and tests/held_ledger.json holds each of its test ids as RETIRED with the same word. Of T8's eight, test_advanced_keep_on
# and the two usagestop legacy files left REFERENCE_ONLY earlier for the Rust lanes (seats keep_on, inthost's H3a), and
# capability_pairs, manual_switch and report_github stay: each still covers what car-adv ships (the maintainer's to decide).
# tests/test_rust_lanes.py RetiredT8Tests holds every entry.
RETIRED_T8 = {
    "test_advanced_courier_stream_headers.py": "2026-12-14, DECISIONS.md T8 (the maintainer's yes of 2026-12-06; into "
                                               "beta.8 by the maintainer's answer of 2026-12-14): courier.http.stream's "
                                               "deadline over a connection and its headers - its only caller was "
                                               "courier.pythonorg, retired with the Python picker (D8); car-adv has no "
                                               "stream (courier/http.rs: not ported) and no archive ships the Python courier",
    "test_advanced_start_wait.py": "2026-12-14, DECISIONS.md T8 (the maintainer's yes of 2026-12-06; into beta.8 by the "
                                   "maintainer's answer of 2026-12-14): core's start wait held against the Python card's "
                                   "restart wait (control.pythons) - the card was retired by D8 (car-adv's control/mod.rs: "
                                   "not ported); core's own half, CHOSEN_START_TIMEOUT and CHOSEN_ASK_SECONDS, stays held "
                                   "by tests/test_chosen_start_wait.py on both rust-core lanes",
}
# What the release's build and publish take after the tests, for --plan's release line: the release run took 83-90 minutes
# with 65-67 of them the Python parts (release.yml's old `test` comment), so build and publish about 20.
RELEASE_BUILD = 20 * 60.0
RELEASE_REST_PARTS = 2


def release_files() -> list:
    """Every file of the Python release lane, `<suite>/<name>`: tests/ as the standard edition, src/advanced/tests as the
    advanced one (scripts/test_parts.py LANES["release"])."""
    return parts_module().lane_files("release")


def rust_jobs() -> dict:
    """Each file a Rust job of rust.yml runs, with the jobs that run it: the core lanes (tests/ in each edition's lane),
    the proxy's GREEN files but its window modules (ledger.run leaves them out), and FILES_STEP."""
    found = {}
    for lane in LANES:
        for name in files(lane):
            found.setdefault(name, []).append("rust-core %s" % lane)
    ledger = deal.ledger()
    for name in deal.green():
        if not ledger.page_file(name):
            found.setdefault(deal.PROXY_PREFIX + name, []).append("rust-proxy")
    for name in FILES_STEP:
        found.setdefault(name, []).append("rust-proxy (its real-launcher step)")
    return found


def release_rest() -> list:
    """The release lane's files no Rust job runs, in the lane's order, but the retired ones (RETIRED_T8): what
    release.yml's `test` job runs."""
    ran = rust_jobs()
    return [name for name in release_files() if name not in ran and name.rsplit("/", 1)[-1] not in RETIRED_T8]


def rest_reason(path: str) -> str:
    """Why no Rust job runs a file of the rest."""
    name = path.rsplit("/", 1)[-1]
    ledger = deal.ledger()
    if not path.startswith(deal.PROXY_PREFIX):
        return "not in a Rust lane's suite"
    if ledger.page_file(name):
        return "window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py)"
    if name in ledger.RUN_WAITS:
        return "not GREEN in the proxy: waits for %s" % ledger.RUN_WAITS[name][0]
    return "not GREEN in the proxy"


def inventory() -> list:
    """(file, where it runs, why, kind) for every file of the release lane; `kind` is `reference-only` (REFERENCE_ONLY) or
    `core-independent` for a file of the rest, `retired` for one RETIRED_T8 took out of the release, and empty for a file
    a Rust job runs."""
    ran = rust_jobs()
    rows = []
    for path in release_files():
        name = path.rsplit("/", 1)[-1]
        if path in ran:
            rows.append((path, ", ".join(ran[path]), "", ""))
        elif name in RETIRED_T8:
            rows.append((path, "retired (python-lanes.yml's weekly reference lane only)", RETIRED_T8[name], "retired"))
        else:
            kind = "reference-only" if name in REFERENCE_ONLY else "core-independent"
            rows.append((path, "release.yml test (Python)", REFERENCE_ONLY.get(name) or rest_reason(path), kind))
    return rows


def inventory_lines(markdown: bool) -> list:
    rows = inventory()
    rest = [row for row in rows if row[1].startswith("release.yml")]
    retired = [row for row in rows if row[3] == "retired"]
    count = lambda word: sum(1 for row in rows if word in row[1].split(", "))  # noqa: E731
    lines = ["release lane (scripts/test_parts.py --lane release): %d files, %d of tests/ and %d of src/advanced/tests" % (
                 len(rows), sum(row[0].startswith("tests/") for row in rows),
                 sum(row[0].startswith(deal.PROXY_PREFIX) for row in rows)),
             "run by rust-core standard: %d; by rust-core advanced: %d; by rust-proxy: %d (and %d by its real-launcher "
             "step)" % (count("rust-core standard"), count("rust-core advanced"), count("rust-proxy"),
                        count("rust-proxy (its real-launcher step)")),
             "run by no Rust job, so by release.yml's test job on Python: %d (%d core-independent, %d reference-only); "
             "left out of the release: %d (retired: %s)" % (
                 len(rest), sum(row[3] == "core-independent" for row in rest),
                 sum(row[3] == "reference-only" for row in rest), len(retired),
                 ", ".join(row[0].rsplit("/", 1)[-1] for row in retired) or "none")]
    if not markdown:
        return lines + ["  %-62s %-17s %s" % (row[0], row[3], row[2]) for row in rest + retired]
    table = ["| file | kind | why no Rust job runs it |", "|---|---|---|"]
    table += ["| `%s` | %s | %s |" % (row[0], row[3], row[2].replace("|", "/")) for row in rest + retired]
    return ["- " + line for line in lines] + [""] + table


def release_plan(counts: dict) -> list:
    """The release run's expected wall: rust.yml's (deal.plan) beside the rest's longest part, then build and publish."""
    lines = deal.plan(counts)
    rust = deal.BUILD + max(float(line.split("expected (")[0].split()[-2]) + deal.SETUP
                           for line in lines if line.startswith("  part "))
    parts = parts_module()
    rest = release_rest()
    seconds = deal.filled(rest, dict(parts.python_load_durations("release")))
    dealt = parts.deal(rest, RELEASE_REST_PARTS, dict(parts.python_load_durations("release")))
    longest = max(sum(seconds[name] for name in part) for part in dealt) + deal.SETUP
    jobs = 2 + 1 + 1 + 1 + 2 * counts["standard"] + counts["proxy"] + 1
    lines.append("release.yml: rust (rust.yml: %d jobs, the gate among them) and test (the rest, %d files in %d parts, the "
                 "longest %.1f min) at once; build when both pass, %.0f min, publish after it" % (
                     jobs, len(rest), RELEASE_REST_PARTS, longest / 60, RELEASE_BUILD / 60))
    lines.append("expected wall of release.yml: %.0f min (rust %.0f min, then build and publish %.0f); %d jobs in all, at "
                 "most %d at once" % ((max(rust, longest) + RELEASE_BUILD) / 60, rust / 60, RELEASE_BUILD / 60,
                                      jobs + RELEASE_REST_PARTS + 2, 2 * counts["standard"] + counts["proxy"] + 2
                                      + RELEASE_REST_PARTS))
    return lines


def run_release_rest(part, verbose: bool, annotate: bool, outcomes: str | None = None,
                     seconds: str | None = None, names: list | None = None) -> int:
    """release.yml's `test` job, and test.yml's `rest` (from v0.6.27-beta.3): release_rest(), or part K of N of it dealt by
    the release lane's Python seconds, each suite in one of test_parts' workers with the release lane's environment for
    it - the Python core, as the lane ran them. `outcomes` and `seconds`: test_parts' files of the run, lane `release`
    (durations.yml takes the seconds into the release lane's table; test_parts --held reads the outcomes). `names`: these
    of its files alone."""
    parts = parts_module()
    names = release_rest() if names is None else names
    if part:
        names = parts.deal(names, part[1], dict(parts.python_load_durations("release")))[part[0] - 1]
    where = "the release's rest" + (" part %d of %d" % part if part else "")
    merged = {"outcomes": {}, "seconds": {}, "counts": {}, "ok": True, "files": list(names)}
    if part:
        merged["part"] = "%d/%d" % part
    for suite, environment in parts.LANES["release"]:
        mine = [name.split("/")[-1] for name in names if name.rsplit("/", 1)[0] == suite]
        if not mine:
            continue
        parts.say("%s: %s, %d of its files" % (where, suite, len(mine)))
        code, output, record = parts.run_worker(suite, mine, environment, verbose)
        passed = code == 0 and record.get("ok") is True
        merged["ok"] = merged["ok"] and passed
        merged["outcomes"].update(record.get("outcomes", {}))
        merged["seconds"].update(record.get("seconds", {}))
        for name, value in record.get("counts", {}).items():
            merged["counts"][name] = merged["counts"].get(name, 0) + value
        if not passed and annotate:
            parts.say(parts.annotation(suite, where, output))
    ran = merged["counts"].get("run", 0)
    count = part[1] if part else 1
    if outcomes:
        parts.write_outcomes(outcomes, "release", count, merged)
    if seconds:
        parts.write_seconds(seconds, "release", count, merged)
    code = 0 if merged["ok"] and ran else 1
    parts.say("%s: %d files, %d tests: %s" % (where, len(names), ran, "OK" if code == 0 else "FAILED"))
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
    """The advanced proxy's GREEN files, or part K of N of them dealt by what each took (rust_deal: the Rust table's figure,
    else twice the advanced lane's on Python), by name. The union of the parts is the GREEN list, no file twice."""
    names = deal.green()
    if not names:
        raise SystemExit("the advanced proxy has no GREEN file")
    if not part:
        return names
    return deal.run_names(deal.deal("proxy", part[1])[part[0] - 1])


def proxy_reach(ledger, scratch: Path, workers: list, outcomes: dict):
    """The advanced proxy's Rust lane under the reach recorder (ledger.py unedited): its `_lane` and refpython's
    `script_command` it starts test_parts' worker by, wrapped for this run. A Rust lane's worker becomes reach.py's
    `--worker` with test_parts' own command after `--`; the reference lane runs as it does. Returns the function that puts
    both back."""
    state = {"out": None}
    lane, command = ledger._lane, ledger.refpython.script_command

    def wrapped_lane(files, proxied, scratch_, debug):
        out = scratch / ("proxy-%d.json" % len(workers)) if proxied else None
        state["out"] = out
        try:
            found = lane(files, proxied, scratch_, debug)
        finally:
            state["out"] = None
        if out is not None:
            try:
                workers.append(json.loads(out.read_text(encoding="utf-8")))
            except (OSError, ValueError):
                workers.append({"records": {}})
            outcomes.update(ledger._outcomes(found[0]))
        return found

    def wrapped_command(path, *arguments, **options):
        if state["out"] is None or Path(path).name != "test_parts.py" or arguments[:1] != ("--worker",):
            return command(path, *arguments, **options)
        return command(REACH, "--worker", str(state["out"]), "--", path, *arguments, **options)

    ledger._lane, ledger.refpython.script_command = wrapped_lane, wrapped_command

    def undo():
        ledger._lane, ledger.refpython.script_command = lane, command
    return undo


def proxy_outcomes(ledger, kept: dict, unseen: list):
    """ledger.py's `_lane` (unedited) wrapped for the run: each lane's outcomes, test by test, into `kept` ("rust" and
    "reference"), and what its worker's document watch found (test_parts.py) into `unseen`. Returns the function that puts
    it back."""
    lane = ledger._lane

    def wrapped_lane(files, proxied, scratch_, debug):
        found = lane(files, proxied, scratch_, debug)
        kept["rust" if proxied else "reference"].update(ledger._outcomes(found[0]))
        unseen.extend(line for line in found[0].get("unseen") or () if line not in unseen)
        return found

    ledger._lane = wrapped_lane

    def undo():
        ledger._lane = lane
    return undo


def write_proxy_outcomes(path: str, part, names: list, kept: dict, intended: dict) -> None:
    """The proxy's outcomes as test_parts writes a lane's (lane `proxy`): the Rust lane's in `outcomes`, the reference's
    beside them, and the ledger's intended differences (RUN_INTENDED), for test_parts --held."""
    document = {"lane": "proxy", "parts": part[1] if part else 1, "python": sys.version.split()[0]}
    if part:
        document["part"] = "%d/%d" % part
    document.update({"files": [deal.PROXY_PREFIX + name for name in names],
                     "outcomes": dict(sorted(kept["rust"].items())),
                     "reference": dict(sorted(kept["reference"].items())),
                     "intended": dict(sorted(intended.items()))})
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(json.dumps(document, indent=1) + "\n", encoding="utf-8")


def run_proxy(part, report: str | None, reference_python: str, seconds: str | None = None,
              reach: str | None = None, outcomes_file: str | None = None, names: list | None = None) -> int:
    os.environ.update({name: value for name, value in ENVIRONMENT.items() if name != "CODEX_AR_CORE"})
    ledger = _load("rustdiff_advproxy_ledger", HERE / "advproxy" / "ledger.py")
    ledger.refpython.select(reference_python)
    names = proxy_files(part) if names is None else names
    took = {} if seconds else None
    kept = {"rust": {}, "reference": {}}
    unseen = []
    collected = proxy_outcomes(ledger, kept, unseen)
    scratch = tempfile.TemporaryDirectory(prefix="car-rust-proxy-reach-") if reach else None
    workers, outcomes = [], {}
    undo = proxy_reach(ledger, Path(scratch.name), workers, outcomes) if reach else None
    try:
        if not report:
            return ledger.run(names, False, seconds=took) or bool(unseen)
        Path(report).parent.mkdir(parents=True, exist_ok=True)
        with open(report, "w", encoding="utf-8") as copy:
            stdout = sys.stdout
            sys.stdout = _Tee(stdout, copy)
            try:
                print("rust proxy%s: %d GREEN files" % (" part %d/%d" % part if part else "", len(names)), flush=True)
                return ledger.run(names, False, seconds=took) or bool(unseen)
            finally:
                sys.stdout = stdout
    finally:
        if undo is not None:
            undo()
            document = reach_module().part_document(workers, outcomes, "proxy", "%d/%d" % part if part else None,
                                                    [deal.PROXY_PREFIX + name for name in names])
            document["workers"] = len(workers)
            reach_module().write_part(reach, document)
            scratch.cleanup()
        collected()
        for line in unseen:
            parts_module().say("::error title=a module that reads a document::" + line)
        if outcomes_file:
            write_proxy_outcomes(outcomes_file, part, names, kept, dict(getattr(ledger, "RUN_INTENDED", {})))
        if seconds:
            write_seconds(seconds, "proxy", part, took)


# --- the short run of a push that changed only documents ---------------------------------------------------------------
# What test.yml's `documents` job asks for, one of these each: the modules that read a document (documents.py `readers`),
# in every lane the whole run runs them in. Three parts of a core lane, dealt as the lane is.
DOCUMENT_PARTS = 3
DOCUMENT_RUNS = tuple("%s-%d" % (lane, part) for lane in LANES for part in range(1, DOCUMENT_PARTS + 1)) + ("proxy", "rest")


def document_readers() -> frozenset:
    return _load("rustdiff_documents", HERE / "documents.py").readers()


def document_files(run: str) -> list:
    """The files of one of DOCUMENT_RUNS, `<suite>/<name>`."""
    readers = document_readers()
    if run == "rest":
        return [name for name in release_rest() if name in readers]
    if run == "proxy":
        return [deal.PROXY_PREFIX + name for name in proxy_files(None) if deal.PROXY_PREFIX + name in readers] + [
            name for name in FILES_STEP if name in readers]
    lane, part = run.rsplit("-", 1)
    names = [name for name in files(lane) if name in readers]
    return parts_module().deal(names, DOCUMENT_PARTS, parts_module().load_durations(lane))[int(part) - 1]


def run_documents(run: str, outcomes: str | None, verbose: bool, annotate: bool) -> int:
    """One of DOCUMENT_RUNS, each of its files as the whole run starts it: a core lane's on the Rust core, the proxy's on
    both lanes (and the real launcher's file beside it), the rest on the Python core."""
    names = document_files(run)
    parts_module().say("documents %s: %d files that read a document" % (run, len(names)))
    if run == "rest":
        return run_release_rest(None, verbose, annotate, outcomes, names=names)
    os.environ["CODEX_AR_TRAY_PROBE_EXE"] = str(surface_probe())
    if run != "proxy":
        must = [name for name in MUST_RUN if name in names]
        return run_files(run.rsplit("-", 1)[0], names, outcomes, verbose, must)
    beside = [name for name in names if name in FILES_STEP]
    green = [name for name in names if name not in FILES_STEP]
    code = run_proxy(None, None, "bundled", names=[name[len(deal.PROXY_PREFIX):] for name in green],
                     outcomes_file=outcomes) if green else 0
    if beside:
        code = run_files("advanced", beside, None, verbose, beside) or code
    return code


def write_seconds(path: str, lane: str, part, took: dict) -> None:
    """What the proxy's files took, as test_parts' --seconds file holds a lane's (its keys, the run named when CI has one),
    for rust_deal's refresh."""
    document = {"lane": lane, "parts": part[1] if part else 1, "python": sys.version.split()[0]}
    if part:
        document["part"] = "%d/%d" % part
    if os.environ.get("GITHUB_RUN_ID"):
        document["run"] = os.environ["GITHUB_RUN_ID"]
    document["seconds"] = dict(sorted(took.items()))
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(json.dumps(document, indent=1) + "\n", encoding="utf-8")


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    which = parser.add_mutually_exclusive_group(required=True)
    which.add_argument("--lane", choices=LANES)
    which.add_argument("--proxy", action="store_true", help="the advanced proxy's GREEN files on both lanes")
    which.add_argument("--plan", action="store_true", help="print the deal and rust.yml's expected wall; run nothing")
    which.add_argument("--refresh-seconds", nargs="+", metavar="PATH",
                       help="write the Rust durations table from a run's seconds files, when worth it (rust_deal.py)")
    which.add_argument("--estimate-missing", action="store_true",
                       help="give the core lanes' files the Rust table lacks the lane's median (rust_deal.py)")
    which.add_argument("--release-rest", action="store_true",
                       help="release.yml's test job: the release lane's files no Rust job runs, on Python")
    which.add_argument("--python-share", nargs="+", metavar="DIR",
                       help="a tests run's rust-outcomes-* folders: the files that ran no Rust, as Python-core seconds "
                            "(with --rest and --out; durations.yml)")
    which.add_argument("--documents", choices=DOCUMENT_RUNS, metavar="RUN",
                       help="test.yml's documents job: the modules of %s that read a document" % ", ".join(DOCUMENT_RUNS))
    which.add_argument("--inventory", action="store_true",
                       help="every file of the release lane and the Rust job that runs it; run nothing")
    parser.add_argument("--markdown", action="store_true", help="with --inventory: as a Markdown table")
    parser.add_argument("--rest", nargs="*", default=[], metavar="DIR",
                        help="with --python-share: the run's seconds-release-rest-* folders (the Python core)")
    parser.add_argument("--out", metavar="DIR", help="with --python-share: where its --seconds files go")
    parser.add_argument("--parts", metavar="standard=N,advanced=N,proxy=N", default="standard=7,advanced=7,proxy=3",
                        help="with --plan or --refresh-seconds: each lane's part count (rust.yml's)")
    parser.add_argument("--before", action="store_true", help="with --plan: the deal as it was, by the Python durations")
    parser.add_argument("--check", action="store_true",
                        help="with --estimate-missing: name the files the table lacks and exit 1 if any; write nothing")
    parser.add_argument("--part", metavar="K/N", help="part K of N")
    parser.add_argument("--files", nargs="+", metavar="SUITE/FILE", help="with --lane: these files alone")
    parser.add_argument("--must-run", nargs="*", default=[], metavar="SUITE/FILE",
                        help="files whose tests must run, not skip, where this run holds them; `built`: every file that "
                             "reads a build")
    parser.add_argument("--outcomes", metavar="FILE", help="every test id's outcome, as test_parts writes it")
    parser.add_argument("--seconds", metavar="FILE", help="this run's seconds per file, as test_parts writes them (--proxy: "
                                                        "what each file took on both lanes)")
    parser.add_argument("--report", metavar="FILE", help="with --proxy: what the run printed, kept")
    parser.add_argument("--reference-python", default="bundled", metavar="bundled|system|PATH")
    parser.add_argument("--annotate", action="store_true")
    parser.add_argument("-v", "--verbose", action="store_true")
    parser.add_argument("--reach", metavar="FILE", default=os.environ.get("CODEX_AR_REACH") or None,
                        help="with --lane, --files or --proxy: what each test reached, into FILE (tests/rustdiff/reach.py; "
                             "default: CODEX_AR_REACH, which rust.yml's steps set)")
    args = parser.parse_args(argv)
    # the reach is the lane's, never the tests': the variable that named it is not handed on to them
    os.environ.pop("CODEX_AR_REACH", None)
    if args.plan:
        counts = deal.parse_counts(args.parts)
        for line in deal.plan(counts, before=True) if args.before else release_plan(counts):
            print(line)
        return 0
    if args.inventory:
        for line in inventory_lines(args.markdown):
            print(line)
        return 0
    if args.python_share:
        if not args.out:
            parser.error("--python-share writes into --out DIR")
        share, lines, runs = deal.python_share(args.python_share, args.rest)
        for line in lines:
            print(line)
        for path in deal.write_share(share, runs, args.out):
            print("written: %s" % path)
        return 0
    if args.estimate_missing:
        if args.check:
            lacking = [(lane, name) for lane, names in deal.missing().items() for name in names]
            for lane, name in lacking:
                print("missing: lane %s: %s has no Rust figure" % (lane, name))
            if lacking:
                table = deal.TABLE.as_posix()
                if deal.TABLE.is_relative_to(deal.ROOT):
                    table = deal.TABLE.relative_to(deal.ROOT).as_posix()
                print("run: python -X utf8 tests/rustdiff/rust_lanes.py --estimate-missing, and commit %s" % table)
            return 1 if lacking else 0
        lines = deal.estimate_missing()
        for line in lines:
            print(line)
        print("written: %s" % deal.TABLE if lines else "kept: every file the core lanes run has a Rust figure")
        return 0
    if args.refresh_seconds:
        written, lines = deal.refresh_seconds(args.refresh_seconds, deal.parse_counts(args.parts))
        for line in lines:
            print(line)
        if written:
            print("written: %s" % deal.TABLE)
        elif any(line.startswith("refused: ") for line in lines):
            print("kept: the fresh seconds leave a lane unmeasured")
        else:
            print("kept: no lane's longest part shrinks by %d%% and %d minutes, and no file is dealt by a figure %g times "
                  "and a minute from what it took" % (round(deal.parts_module().REFRESH_FRACTION * 100),
                                                      round(deal.parts_module().REFRESH_SECONDS / 60),
                                                      deal.parts_module().STALE_FACTOR))
        return 0
    if args.documents:
        if args.part or args.files or args.must_run or args.report or args.reach or args.seconds:
            parser.error("--documents takes -v, --annotate and --outcomes only")
        return run_documents(args.documents, args.outcomes, args.verbose, args.annotate)
    part = parts_module().parse_part(args.part) if args.part else None
    if args.release_rest:
        if args.files or args.must_run or args.report or args.reach:
            parser.error("--release-rest takes --part, -v, --annotate, --outcomes and --seconds only")
        return run_release_rest(part, args.verbose, args.annotate, args.outcomes, args.seconds)
    if args.proxy and (args.files or args.must_run):
        parser.error("--proxy takes --part, --report, --seconds, --outcomes and --reference-python only")
    if BUILT in args.must_run:
        args.must_run = sorted({*args.must_run, *MUST_RUN} - {BUILT})
    for path in args.must_run:
        if not (ROOT / path).is_file():
            parser.error("--must-run %s: no such file" % path)
    lacking = missing(args.must_run)
    for line in lacking:
        print("::error title=rust lane::" + line)
    if lacking:
        return 1
    if args.proxy:
        return run_proxy(part, args.report, args.reference_python, args.seconds, args.reach, args.outcomes)
    os.environ["CODEX_AR_TRAY_PROBE_EXE"] = str(surface_probe())
    if args.files:
        if part or args.seconds:
            parser.error("--files runs the files named, not a part")
        return run_files(args.lane, args.files, args.outcomes, args.verbose, args.must_run, args.reach)
    extra = (["-v"] if args.verbose else []) + (["--annotate"] if args.annotate else []) + (
        ["--seconds", args.seconds] if args.seconds else [])
    return run_lane(args.lane, part, extra, args.outcomes, args.must_run, args.reach)


if __name__ == "__main__":
    sys.exit(main())
