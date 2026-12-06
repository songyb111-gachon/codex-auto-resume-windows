"""The core proxy's proof (TESTS-RUST-DESIGN 6): a test file, run on the reference lane and on the Rust lane through the
core proxy, test by test, as advproxy/ledger.py proves the advanced files.

    python -X utf8 tests/rustdiff/coreproxy/ledger.py                       every CORE-LEDGER row, checked against the tree
    python -X utf8 tests/rustdiff/coreproxy/ledger.py --run FILE ... [--edition standard|advanced] [--json OUT]
    python -X utf8 tests/rustdiff/coreproxy/ledger.py --faults FILE ... [--methods m1,m2] [--json OUT]

`--run` runs each file (tests/test_*.py) once on each lane through scripts/test_parts.py's worker - the reference lane
(the v0.6.26 Python core: no CODEX_AR_CORE) and the Rust lane (CODEX_AR_CORE=rust: the shim, the engine proxy and the
core proxy, CODEX_AR_COREPROXY_COUNT counting each forwarded call) - and prints per file: the tests HELD (passed on both,
and the file reached the core proxy), DIFFER (passed on the reference, not on Rust: a real difference or a limit of the
proxy, named one by one), and the forwarded calls made. `--faults` runs the Rust lane once per forwarded method with
CAR_COREPROXY_FAULT=<method> (car-harness coreproxy_store.rs `fault`: that method's answer changed) and records the test
ids each fault killed (passed without it, not with it): a forward no test kills is not counted as held.

Both lanes run on the interpreter running this script by default (the lanes' own CI Python); `--reference-python
bundled|system|PATH` runs them on refpython's choice instead, as advproxy/ledger.py does. Each lane's homes are a scratch
profile of the run (advproxy/ledger.py `lane_environment`): nothing reads this PC's Codex home or installation.

CORE-LEDGER (beside this file) is the record: one row a test file, tab-separated -
    file    edition    held    differ    seat    forwards
`held` the count of test ids passed on both lanes with the proxy reached, `differ` the count of DIFFER ids (each in
DIFFERS below with its reason). Rows only grow; a row leaves only with the forward that made it.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
LEDGER = HERE / "CORE-LEDGER"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
COLUMNS = ("file", "edition", "held", "differ", "seat", "forwards")


def _load(name, path):
    found = sys.modules.get(name)
    if found is None:
        spec = importlib.util.spec_from_file_location(name, path)
        found = importlib.util.module_from_spec(spec)
        sys.modules[name] = found
        spec.loader.exec_module(found)
    return found


table = _load("rustdiff_coreproxy_table", HERE / "table.py")

# A test that passes on the reference and not on Rust, with why (ledger --run names them): kept here so CORE-LEDGER's
# `differ` count is explained id by id. "limit": the test reaches into the reference's internals in a way no forward can
# carry (it replaces the store's connection, or patches the reference's sqlite3 module); "differ": a real difference of
# the Rust core, for the main session (file:line of the Python side, both answers).
DIFFERS: dict = {
    # seat coreproxy-store (run 2026-12-06, standard edition, Python 3.13.15)
    "test_store.CrashInjectionTests.test_T19_register_with_a_parent_is_all_or_nothing": ('limit', "replaces the store's `_connection` with a crashing one (tests/test_store.py:763): car-store's own connection, in car-harness, is not the object the test replaced, so nothing crashes"),
    "test_store.CrashInjectionTests.test_T19_reserve_is_all_or_nothing": ('limit', "replaces the store's `_connection` with a crashing one (tests/test_store.py:763): car-store's own connection, in car-harness, is not the object the test replaced, so nothing crashes"),
    "test_store.MigrationTests.test_T19_T37_a_crash_during_migration_leaves_the_old_schema_or_the_new": (
        "limit", "patches the reference's `store.sqlite3.connect` (tests/test_store.py:1649, 1662) to count and crash its "
                 "connections: car-store's are Rust's, so none is counted (IndexError on the empty list)"),
    "test_store.ResendClaimTests.test_it_claims_one_once_and_charges_neither_an_attempt_nor_a_link": ('limit', "the claim's ledger is the test's Paying plug, whose claim_ledger is its own (tests/test_store.py:1746): refused by the core proxy, as test_launch_pool's"),
    "test_store.ResendClaimTests.test_it_refuses_what_may_not_be_resent_and_writes_nothing": ('limit', "the claim's ledger is the test's Paying plug, whose claim_ledger is its own (tests/test_store.py:1746): refused by the core proxy, as test_launch_pool's"),
    "test_store.StoreTests.test_a_row_with_a_column_this_version_does_not_know_is_a_record_schema_error": (
        "differ", "a column added by another connection after car-store's opened (ALTER TABLE, tests/test_store.py:431): "
                  "the reference reads the row as `SELECT *` sees it now and raises RecordSchemaMismatch 'Invalid record "
                  "schema' (src/codex_auto_resume/store/session.py:142 `_row`, validate.py); car-store takes the column "
                  "names before the first step (rust/crates/car-store/src/value.rs:231-232 `rows`), from the statement "
                  "prepared on its stale schema, and returns the row without the new column - no raise"),
    "test_launch_pool.NoPoolTests.test_an_answer_core_does_not_take_starts_no_thread": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
    "test_launch_pool.PoolTests.test_a_pause_committed_after_the_claim_stops_the_launch_and_the_claim_is_given_back": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
    "test_launch_pool.PoolTests.test_a_worker_that_cannot_open_its_store_launched_nothing": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
    "test_launch_pool.PoolTests.test_a_worker_whose_send_raised_leaves_an_uncertain_submission": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
    "test_launch_pool.PoolTests.test_every_claim_is_the_tick_threads_and_none_waits_for_a_free_worker_inside_it": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
    "test_launch_pool.PoolTests.test_one_conversation_never_has_two_in_flight": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
    "test_launch_pool.PoolTests.test_the_tick_returns_only_after_every_receipt_is_settled": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
    "test_launch_pool.PoolTests.test_two_conversations_receipts_are_waited_for_at_once": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
}


def read_ledger(path: Path = LEDGER) -> list:
    """CORE-LEDGER's rows as dicts (COLUMNS), comments and blank lines left out."""
    rows = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        cells = line.split("\t")
        if len(cells) != len(COLUMNS):
            raise ValueError("CORE-LEDGER row has %d cells, not %d: %r" % (len(cells), len(COLUMNS), line))
        row = dict(zip(COLUMNS, cells))
        row["held"], row["differ"] = int(row["held"]), int(row["differ"])
        rows.append(row)
    return rows


def _lane_environment(base: dict, profile: Path) -> dict:
    """advproxy/ledger.py's lane guard: every home and installation root inside the run's scratch profile."""
    advledger = _load("rustdiff_advproxy_ledger_for_core", HERE.parent / "advproxy" / "ledger.py")
    return advledger.lane_environment(base, profile)


def _lane(files, rust: bool, edition: str, scratch: Path, fault: str | None = None, python: str | None = None):
    tag = ("rust" if rust else "python") + ("-" + fault if fault else "")
    report = scratch / (tag + ".json")
    counts = scratch / (tag + "-counts.txt")
    paths = ["src", os.path.join("advanced", "src")] if edition == "advanced" else ["src"]
    base = dict(os.environ, PYTHONPATH=os.pathsep.join(paths))
    for name in ("CODEX_AR_CORE", "CODEX_AR_EDITION", "CAR_COREPROXY_FAULT", "CODEX_AR_COREPROXY_COUNT",
                 "CODEX_AR_COREPROXY"):
        base.pop(name, None)
    if edition == "advanced":
        base["CODEX_AR_EDITION"] = "advanced"
    if rust:
        base.update(CODEX_AR_CORE="rust", CODEX_AR_COREPROXY_COUNT=str(counts))
        if fault:
            base["CAR_COREPROXY_FAULT"] = fault
    environment = _lane_environment(base, scratch / ("profile-" + tag))
    command = [python or sys.executable, "-X", "utf8", str(ROOT / "scripts" / "test_parts.py"), "--worker", "tests",
               "--report", str(report), *files]
    if python is not None and python != sys.executable:
        refpython = _load("rustdiff_refpython_for_core", HERE.parent / "refpython.py")
        command = refpython.script_command(ROOT / "scripts" / "test_parts.py", "--worker", "tests", "--report",
                                           str(report), *files, paths=[ROOT, ROOT / "src", ROOT / "tests"],
                                           guard=False)
    subprocess.run(command, cwd=str(ROOT), env=environment, creationflags=NO_WINDOW, capture_output=True)
    outcomes = {}
    if report.is_file():
        found = json.loads(report.read_text(encoding="utf-8"))
        outcomes = dict(found.get("outcomes") or {}) if isinstance(found, dict) else {}
    calls = {}
    if counts.is_file():
        for line in counts.read_text(encoding="utf-8").splitlines():
            for call, number in json.loads(line)["counts"].items():
                calls[call] = calls.get(call, 0) + number
    return outcomes, calls


def judge(want: dict, got: dict, calls: dict) -> dict:
    """HELD, DIFFER and the rest of one file's two lanes."""
    reached = sum(calls.values()) > 0
    held = sorted(key for key, outcome in got.items() if outcome == "pass" and want.get(key) == "pass" and reached)
    differ = sorted(key for key, outcome in want.items() if outcome == "pass" and got.get(key) != "pass")
    gained = sorted(key for key, outcome in got.items() if outcome == "pass" and want.get(key) not in (None, "pass"))
    return {"held": held, "differ": differ, "gained": gained, "reached": reached,
            "reference": len(want), "rust": len(got)}


def run(files, edition: str, python: str | None, out: dict) -> int:
    worst = 0
    for name in files:
        started = time.perf_counter()
        with tempfile.TemporaryDirectory(prefix="car-coreproxy-") as scratch:
            scratch = Path(scratch)
            want, _ = _lane([name], False, edition, scratch, python=python)
            got, calls = _lane([name], True, edition, scratch, python=python)
        verdict = judge(want, got, calls)
        verdict.update(calls=calls, seconds=round(time.perf_counter() - started, 1), outcomes_rust=got,
                       outcomes_reference=want)
        out[name] = verdict
        worst = worst or (1 if verdict["differ"] or not verdict["reached"] else 0)
        print("%-44s held %d  differ %d  gained %d  (reference %d, rust %d tests)  forwarded calls %d  %.0fs" % (
            name, len(verdict["held"]), len(verdict["differ"]), len(verdict["gained"]), verdict["reference"],
            verdict["rust"], sum(calls.values()), verdict["seconds"]), flush=True)
        for key in verdict["differ"]:
            print("    DIFFER %s  (reference pass, rust %s)" % (key, got.get(key, "absent")), flush=True)
    return worst


def faults(files, edition: str, python: str | None, methods, out: dict) -> int:
    """Each method's fault on each file's Rust lane: the ids it killed (passed without it, not with it)."""
    with tempfile.TemporaryDirectory(prefix="car-coreproxy-faults-") as scratch:
        scratch = Path(scratch)
        base, used = {}, {}
        for name in files:
            got, calls = _lane([name], True, edition, scratch, python=python)
            base[name] = got
            for call in calls:
                if call.startswith("coreproxy.store.call "):
                    used.setdefault(call.split(" ", 1)[1], set()).add(name)
                elif call == "coreproxy.store.open":
                    used.setdefault("open", set()).add(name)
        for method in (methods or sorted(used)):
            killed = []
            for name in sorted(used.get(method, ())):
                got, _ = _lane([name], True, edition, scratch, fault=method, python=python)
                killed += sorted(key for key, outcome in base[name].items()
                                 if outcome == "pass" and got.get(key) != "pass")
            out[method] = {"files": sorted(used.get(method, ())), "killed": killed}
            print("%-26s files %d  killed %d%s" % (method, len(used.get(method, ())), len(killed),
                                                  ("  e.g. " + killed[0]) if killed else "  NOT KILLED"), flush=True)
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--run", nargs="+")
    parser.add_argument("--faults", nargs="+")
    parser.add_argument("--methods", help="comma-separated: the forwarded methods to fault (default every one used)")
    parser.add_argument("--edition", choices=("standard", "advanced"), default="standard")
    parser.add_argument("--reference-python", metavar="bundled|system|PATH")
    parser.add_argument("--json", help="the verdicts, every test id, written here")
    args = parser.parse_args()
    python = None
    if args.reference_python:
        refpython = _load("rustdiff_refpython_for_core", HERE.parent / "refpython.py")
        refpython.select(args.reference_python)
        python = str(refpython.interpreter())
    out, code = {}, 0
    if args.run:
        code = run(args.run, args.edition, python, out)
    elif args.faults:
        code = faults(args.faults, args.edition, python, args.methods.split(",") if args.methods else None, out)
    else:
        for row in read_ledger():
            print("%-44s %-9s held %4d  differ %3d  %s  %s" % (row["file"], row["edition"], row["held"], row["differ"],
                                                              row["seat"], row["forwards"]))
        return 0
    if args.json:
        Path(args.json).write_text(json.dumps(out, indent=1, sort_keys=True), encoding="utf-8")
    return code


if __name__ == "__main__":
    sys.exit(main())
