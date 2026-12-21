"""How rust.yml deals its Rust-core parts and the advanced proxy's parts, and how that deal is refreshed (seat ciopt).

rust.yml's `rust-core` job runs tests/ with the Rust core in parts, and `rust-proxy` the advanced proxy's GREEN files in
parts. A part is as long as its files take ON RUST, which is not what they take on Python: the Rust core starts a process
where Python called a function, so one file takes twice as long and another the same, and a deal by the Python lanes'
tests/data/durations.json left the advanced lane's parts at 22 to 59 minutes (run 47100024302). So these parts are dealt by
tests/data/rust_durations.json, which holds only Rust seconds, in three tables:

* `standard` and `advanced` - tests/<file> in that edition's lane, as scripts/test_parts.py's --seconds writes them.
* `proxy` - src/advanced/tests/<file>: both lanes of one file (the reference on the bundled Python, then Rust), as
  `rust_lanes.py --proxy --seconds` writes them.

Never merged into the Python tables: tests/data/durations.json is the Python core's, and the two do not mean the same thing.
From v0.6.27-beta.3 (seat gate; the maintainer's answer of 2026-12-07) `python_share` hands durations.yml the one part of a Rust
run that is a Python-core measurement: a file every test of which reached no Rust (tests/rustdiff/reach.py: PYTHON or
CORE-INDEPENDENT, so the Rust core was never asked and the file ran as the Python lane runs it), and the release lane's rest,
which runs on the Python core. A file any test of which reached Rust, was skipped, or was not recorded is never handed on. A
file a
Rust table lacks is dealt by the Python lane's figure for it (a core file: its lane's table, then the figure for every lane;
a proxy file: twice the advanced lane's figure, one run on each lane, and SPAWN seconds for the two interpreters and the
server it starts), then by the median of what is known, as scripts/test_parts.py's `deal` does. The same files, count and
tables always give the same parts.

.github/workflows/rust-durations.yml refreshes the table from a green rust.yml run on dev: `rust_lanes.py --refresh-seconds
DIR --parts standard=7,advanced=7,proxy=4` reads every `seconds.json` of the run's `rust-outcomes-*` and `rust-proxy-*`
artifacts and writes the table when a lane's longest part would shrink by test_parts' REFRESH_FRACTION and REFRESH_SECONDS, or
a file is dealt by a figure far from what it took (STALE_FACTOR, STALE_SECONDS) - the same rules, the same words in its report.

Not a test module (no `test_` prefix).
"""
from __future__ import annotations

import importlib.util
import json
import os
from pathlib import Path
import shutil
import statistics
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
TABLE = ROOT / "tests" / "data" / "rust_durations.json"
CORE_LANES = ("standard", "advanced")
LANES = CORE_LANES + ("proxy",)
# What the proxy's files are keyed by, as the advanced lane's Python table keys them.
PROXY_PREFIX = "src/advanced/tests/"
# Seconds a proxy file costs beyond its tests' own, on both lanes together: two worker interpreters, and the Rust lane's
# advserve started and stopped. 218 files took 5160 s in run 47100024302 against 2037 s of tests a lane on Python:
# (5160 - 2 * 2037) / 218 = 5.
SPAWN = 5.0
# What a part costs before its first test: the checkout, the Python, the build downloaded (30-60 s in that run), and for
# the proxy's last part the real-launcher step (21 s there). Only the dry run uses them.
SETUP = 60.0
PAGE_STEP = 25.0
# rust-build's own time before a core or proxy part can start (14.7 minutes of cargo and the upload in that run).
BUILD = 15 * 60.0

_PARTS = "rustdiff_rust_lanes_test_parts"
_LEDGER = "rustdiff_advproxy_ledger"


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
    """scripts/test_parts.py as a copy of its own - the lane table is changed in it (rust_lanes.run_lane), never in a
    test_parts another module loaded - whose `load_durations` is the Rust deal's: a core lane's figures are the Rust table's
    over the Python lane's (core_durations). The Python function stays as `python_load_durations`."""
    module = _load(_PARTS, ROOT / "scripts" / "test_parts.py")
    if not hasattr(module, "python_load_durations"):
        module.python_load_durations = module.load_durations

        def load_durations(lane=None, path=None):
            if lane in CORE_LANES and path is None:
                return core_durations(lane)
            return module.python_load_durations(lane, path)

        module.load_durations = load_durations
    return module


def ledger():
    return _load(_LEDGER, HERE / "advproxy" / "ledger.py")


# --- the table -------------------------------------------------------------------------------------

def read_table(path: Path | None = None) -> dict:
    """The table's three lanes, each a dict of seconds per file (an entry that is not a number of seconds is left out);
    a file that cannot be read holds nothing."""
    parts = parts_module()
    try:
        document = json.loads((path or TABLE).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        document = {}
    lanes = document.get("lanes") if isinstance(document, dict) else None
    lanes = lanes if isinstance(lanes, dict) else {}
    return {lane: parts.seconds_table(lanes.get(lane)) for lane in LANES}


def core_durations(lane: str, path: Path | None = None) -> dict:
    """What a core lane's files are dealt by: the Python lane's seconds for each, and over them the Rust table's."""
    figures = dict(parts_module().python_load_durations(lane))
    figures.update(read_table(path).get(lane, {}))
    return figures


def green() -> list:
    """The proxy's GREEN files, by name, sorted."""
    return sorted(ledger().GREEN)


def lane_files(lane: str) -> list:
    """The lane's files as its table keys them, in the order the deal takes them: tests/<file> for a core lane (the advanced
    lane's own src/advanced/tests are the proxy's), src/advanced/tests/<file> for the proxy."""
    if lane == "proxy":
        return [PROXY_PREFIX + name for name in green()]
    return [name for name in parts_module().lane_files(lane) if name.startswith("tests/")]


def proxy_durations(path: Path | None = None) -> dict:
    """What each proxy file is dealt by: the Rust table's figure; else twice the advanced lane's Python figure and SPAWN; a
    window module (`ledger.page_file`: left out of this run, one at a time under the GUI lock elsewhere) nothing, so it
    sits wherever it falls and weighs nothing. A file with none of these is absent, and `deal` gives it the median."""
    found = ledger()
    table = read_table(path).get("proxy", {})
    advanced = parts_module().python_load_durations("advanced")
    figures = {}
    for key in lane_files("proxy"):
        if found.page_file(key[len(PROXY_PREFIX):]):
            figures[key] = 0.0
        elif key in table:
            figures[key] = table[key]
        elif key in advanced:
            figures[key] = 2 * advanced[key] + SPAWN
    return figures


def durations(lane: str, path: Path | None = None) -> dict:
    """What a lane's files are dealt by (core_durations, proxy_durations)."""
    return proxy_durations(path) if lane == "proxy" else core_durations(lane, path)


def deal(lane: str, count: int, path: Path | None = None) -> list:
    """The lane's files in `count` parts: test_parts' deal over the lane's durations. The proxy's, by name; a core lane's
    as `<suite>/<name>`."""
    dealt = parts_module().deal(lane_files(lane), count, durations(lane, path))
    return dealt


def run_names(part: list) -> list:
    """A proxy part's files by name, in the order the deal gave them."""
    return [key[len(PROXY_PREFIX):] for key in part]


def filled(files: list, figures: dict) -> dict:
    """`figures` for each of `files`, a file it lacks counted as the median of those it has (deal's own estimate; one
    second where it has none)."""
    known = [figures[name] for name in files if name in figures]
    estimate = statistics.median(known) if known else 1.0
    return {name: figures.get(name, estimate) for name in files}


# --- the dry run ----------------------------------------------------------------------------------

def plan(counts: dict, path: Path | None = None, before: bool = False) -> list:
    """The deal a run would make, as lines to print: for each lane, each part's file count and expected seconds, and the
    expected wall of rust.yml. `before` is the deal as it was - the core lanes dealt by the Python durations, the proxy as
    one job - valued by the same Rust figures, so the two plans compare."""
    parts = parts_module()
    lines, longest = [], []
    for lane in LANES:
        files = lane_files(lane)
        valued = filled(files, durations(lane, path))
        if lane == "proxy":
            count = 1 if before else counts[lane]
            dealt = parts.deal(files, count, durations(lane, path))
        else:
            count = counts[lane]
            dealt = parts.deal(files, count, filled(files, dict(parts.python_load_durations(lane))) if before
                               else durations(lane, path))
        quiet = sum(1 for name in files if valued[name] == 0.0) if lane == "proxy" else 0
        lines.append("lane %s%s: %d files%s in %d part%s" % (
            lane, " (before: %s)" % ("the Python durations' deal" if lane != "proxy" else "one job") if before else "",
            len(files), " (%d window modules left out)" % quiet if quiet else "", count, "" if count == 1 else "s"))
        for index, part in enumerate(dealt, 1):
            extra = PAGE_STEP if lane == "proxy" and index == count else 0.0
            seconds = sum(valued[name] for name in part) + extra
            lines.append("  part %d/%d: %3d files %6.0f s expected (%4.1f min, %4.1f with its start-up)%s" % (
                index, count, len(part), seconds, seconds / 60, (seconds + SETUP) / 60,
                "  + the real-launcher step" if extra else ""))
            longest.append(seconds + SETUP)
    lines.append("expected wall of rust.yml: rust-build %.0f min + the longest part %.1f min = %.0f min (rebuild and "
                 "package run beside it, 18-19 min)" % (BUILD / 60, max(longest) / 60, (BUILD + max(longest)) / 60))
    return lines


# --- the refresh ------------------------------------------------------------------------------------

SECONDS_FILE = "seconds.json"
# A fresh run that timed less than this share of a lane's files lost parts (a part that never started, an artifact that
# never came): it never rewrites the table.
COMPLETE = 0.9


def read_seconds(paths) -> tuple:
    """Every `seconds.json` under `paths` (a file named, or a folder: `gh run download` leaves one folder for each artifact),
    read and checked: by lane, each file's median over the files that timed it; the files read and the CI runs they name.
    Anything else in a folder - the outcomes beside each seconds file - is not read. Nothing is written."""
    parts = parts_module()
    found, seen = [], set()
    for given in paths:
        path = Path(given)
        for name in sorted(path.rglob(SECONDS_FILE)) if path.is_dir() else [path]:
            same = os.path.normcase(str(name.resolve()))
            if same not in seen:
                seen.add(same)
                found.append(name)
    if not found:
        raise parts.Refused("no %s in %s" % (SECONDS_FILE, ", ".join(map(str, paths))))
    timed, runs = {}, set()
    for name in found:
        try:
            document = json.loads(name.read_text(encoding="utf-8"))
        except (OSError, ValueError) as error:
            raise parts.Refused("%s cannot be read as a seconds file: %s" % (name, error))
        if not (isinstance(document, dict) and document.get("lane") in LANES and isinstance(document.get("seconds"), dict)):
            raise parts.Refused("%s is not a seconds file of a lane there is (--seconds writes one)" % name)
        if set(document) - parts.SECONDS_KEYS:
            raise parts.Refused("%s is not a seconds file: it also holds %s" % (
                name, ", ".join(sorted(set(document) - parts.SECONDS_KEYS))))
        for key, value in parts.seconds_table(document["seconds"]).items():
            timed.setdefault(document["lane"], {}).setdefault(key, []).append(value)
        if document.get("run"):
            runs.add(str(document["run"]))
    if not timed:
        raise parts.Refused("the seconds files given time no file: %s" % ", ".join(map(str, found)))
    return ({lane: {key: statistics.median(values) for key, values in table.items()} for lane, table in timed.items()},
            found, runs)


def write_table(measured: dict, how: str, path: Path | None = None) -> None:
    """`measured`'s figures into their lanes' tables over what those held, the other lanes as they were, a file the lane no
    longer runs dropped. `how` says in the `about` what wrote it."""
    path = path or TABLE
    lanes = read_table(path)
    named = [lane for lane in LANES if lane in measured]
    kept = {lane: set(lane_files(lane)) for lane in LANES}
    for lane in named:
        lanes[lane].update({key: round(value, 1) for key, value in measured[lane].items() if key in kept[lane]})
    document = {
        "about": "Seconds each file took on the Rust core, for tests/rustdiff/rust_lanes.py to deal rust.yml's parts by "
                 "(tests/rustdiff/rust_deal.py): `standard` and `advanced` are the two editions' lanes over tests/, "
                 "`proxy` the advanced proxy's GREEN files (both of a file's lanes together, keyed src/advanced/tests/<file>). "
                 "Never the Python lanes' figures (tests/data/durations.json is test.yml's). The %s last written %s; the "
                 "rest are kept from before." % (", ".join(named) + (" table was" if len(named) == 1 else " tables were"), how),
        "lanes": {lane: {key: lanes[lane][key] for key in sorted(lanes[lane]) if key in kept[lane]} for lane in LANES},
    }
    path.parent.mkdir(parents=True, exist_ok=True)
    # LF on every platform: the table is committed as it is written (rust-durations.yml runs on Windows).
    path.write_bytes((json.dumps(document, indent=2) + "\n").encode("utf-8"))


def missing(path: Path | None = None) -> dict:
    """{core lane: [the files it runs that its Rust table has no figure for]}, files in the lane's order."""
    table = read_table(path)
    return {lane: [name for name in lane_files(lane) if name not in table[lane]] for lane in CORE_LANES}


def estimate_missing(path: Path | None = None) -> list:
    """Give each file a core lane runs and its Rust table lacks the lane's median figure, until rust-durations.yml measures
    it (`rust_lanes.py --estimate-missing`, in the commit that adds the file). Writes the table only when it adds a figure;
    returns a line for each figure added."""
    table, lines, measured = read_table(path), [], {}
    for lane, names in missing(path).items():
        if not names:
            continue
        figures = sorted(table[lane].values())
        middle = len(figures) // 2
        median = (figures[middle] if len(figures) % 2 else (figures[middle - 1] + figures[middle]) / 2) if figures else 0.0
        measured[lane] = {name: round(median, 1) for name in names}
        lines.extend("estimated: lane %s: %s at %.1f s, the lane's median" % (lane, name, round(median, 1)) for name in names)
    if measured:
        write_table(measured, "by --estimate-missing (the lane's median for each file it had no figure for, until "
                              "rust-durations.yml measures them)", path)
    return lines


def gains(medians: dict, counts: dict, path: Path | None = None) -> dict:
    """For each lane `medians` times, its longest part under the current table and under the refreshed one, both predicted
    by the fresh seconds (test_parts' lane_gain), the lanes in LANES' order."""
    parts = parts_module()
    answer = {}
    for lane in LANES:
        if lane in medians:
            files = lane_files(lane)
            answer[lane] = parts.lane_gain(files, counts[lane], durations(lane, path),
                                           {key: value for key, value in medians[lane].items() if key in set(files)})
    return answer


def stale_files(medians: dict, path: Path | None = None) -> list:
    """A line for each file whose lane deals it by a figure far from what it took (test_parts' STALE_FACTOR and
    STALE_SECONDS): one the lane's Rust table lacks, or one far from it. The lanes in LANES' order, files in name order."""
    parts = parts_module()
    found, table = [], read_table(path)
    for lane in LANES:
        if lane not in medians:
            continue
        dealt, have = durations(lane, path), set(lane_files(lane))
        for name, measured in sorted(medians[lane].items()):
            figure, lacking = dealt.get(name, 0.0), name not in table[lane]
            # a file the table lacks is written whatever it took: dealt by its Python figure, a new file of a few seconds was
            # never far enough from it, so new files piled up without a figure until test_rust_ci_deal's cap (five) turned
            # every lane red (dev CI 48670091107, 49147490774)
            if name not in have or (not lacking and abs(measured - figure) < parts.STALE_SECONDS):
                continue
            if lacking or measured > parts.STALE_FACTOR * figure or figure > parts.STALE_FACTOR * measured:
                found.append("stale: lane %s: %s is dealt by %.0f s%s and took %.0f s" % (
                    lane, name, figure, "" if name in table[lane] else " (its Rust table has none)", measured))
    return found


def incomplete(medians: dict, path: Path | None = None) -> list:
    """A line for each lane `medians` holds that timed less than COMPLETE of the files its run holds (a window module of the
    proxy is left out of the run and never timed)."""
    found = []
    for lane in LANES:
        if lane not in medians:
            continue
        figures = durations(lane, path)
        wanted = {name for name in lane_files(lane) if figures.get(name) != 0.0 or lane != "proxy"}
        timed = len(wanted & set(medians[lane]))
        if wanted and timed < COMPLETE * len(wanted):
            found.append("incomplete: lane %s timed %d of its %d files" % (lane, timed, len(wanted)))
    return found


def refresh_seconds(paths, counts: dict, path: Path | None = None) -> tuple:
    """test_parts' refresh_seconds for this table: the fresh seconds are written only when some lane's longest part shrinks
    enough (worth_refreshing) or some file is dealt by a figure far from what it took, and every lane in them is whole
    (COMPLETE). Returns whether the table was written, and a line for each lane saying what its longest part would be, then
    the stale files, then a `refused:` line for each lane that is not whole."""
    parts = parts_module()
    medians, files, runs = read_seconds(paths)
    lines, worth = [], False
    for lane, (before, after) in gains(medians, counts, path).items():
        enough = parts.worth_refreshing(before, after)
        worth = worth or enough
        lines.append("lane %s: longest of %d parts %.1f min under the current table, %.1f min under the fresh one%s" % (
            lane, counts[lane], before / 60, after / 60, " - enough" if enough else ""))
    stale = stale_files(medians, path)
    lines.extend(stale)
    if not (worth or stale):
        return False, lines
    lost = incomplete(medians, path)
    if lost:
        return False, lines + ["refused: %s" % sentence for sentence in lost]
    path = path or TABLE
    source = "" if not runs else " of CI run%s %s" % ("s" if len(runs) > 1 else "", ", ".join(sorted(runs)))
    fresh = path.with_name(path.name + ".fresh")
    try:
        if path.is_file():
            shutil.copyfile(path, fresh)
        write_table(medians, "by --refresh-seconds from %d seconds file%s%s, each file's median over the jobs that timed "
                             "it" % (len(files), "" if len(files) == 1 else "s", source), fresh)
        os.replace(fresh, path)
    finally:
        if fresh.exists():
            fresh.unlink()
    return True, lines


# --- the Python tables' share of a tests run (seat gate, 2026-12-07) -------------------------------------

REACH_FILE = "reach.json"
# The reach classes of a test that ran no Rust: its file's seconds on a rust-core job are what it takes on the Python core.
PYTHON_ONLY = frozenset({"PYTHON", "CORE-INDEPENDENT"})
# The release lane runs tests/ as the standard edition and src/advanced/tests as the advanced one (scripts/test_parts.py LANES).
REST_LANES = (("src/advanced/tests/", "advanced"), ("tests/", "standard"))


def _stem(name: str) -> str:
    return Path(name).stem


def python_share(rust_paths, rest_paths=()) -> tuple:
    """What a tests run measured on the Python core for the standard and advanced lanes' tables: ({lane: {file: seconds}},
    lines). From `rust_paths` (the run's `rust-outcomes-*` folders), each core part's `seconds.json` beside its `reach.json`:
    a file is taken only when the reach holds at least one test of it and every one is PYTHON or CORE-INDEPENDENT; a part
    without its reach gives nothing. From `rest_paths` (the `seconds-release-rest-*` folders), the release lane's rest, all
    on the Python core: src/advanced/tests files to the advanced lane, tests/ files to the standard. Where several parts timed
    one file in one lane, their median. The proxy's seconds are never read (both of a file's lanes, one of them Rust)."""
    parts = parts_module()
    timed, lines, runs = {}, [], set()
    seen = set()

    def folders(paths, name):
        for given in paths:
            path = Path(given)
            if not path.exists():
                continue                    # a run that kept none of these (a folder gh run download never made)
            for found in sorted(path.rglob(name)) if path.is_dir() else [path]:
                same = os.path.normcase(str(found.resolve()))
                if same not in seen:
                    seen.add(same)
                    yield found

    def document(path):
        try:
            loaded = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, ValueError) as error:
            raise parts.Refused("%s cannot be read: %s" % (path, error))
        if not isinstance(loaded, dict):
            raise parts.Refused("%s is not a document of a run" % path)
        return loaded

    for path in folders(rust_paths, SECONDS_FILE):
        seconds = document(path)
        lane = seconds.get("lane")
        if lane not in CORE_LANES or not isinstance(seconds.get("seconds"), dict):
            continue
        beside = path.with_name(REACH_FILE)
        if not beside.is_file():
            lines.append("share: %s has no %s beside it: none of its files is taken" % (path.parent.name, REACH_FILE))
            continue
        reach = document(beside)
        if reach.get("lane") not in (None, lane):
            raise parts.Refused("%s is lane %s's reach beside lane %s's seconds" % (beside, reach.get("lane"), lane))
        classes = {}
        for entry in (reach.get("tests") or {}).values():
            if isinstance(entry, dict):
                classes.setdefault(_stem(str(entry.get("file", ""))), set()).add(entry.get("class"))
        took = reached = 0
        for key, value in parts.seconds_table(seconds["seconds"]).items():
            kinds = classes.get(_stem(key))
            if kinds and kinds <= PYTHON_ONLY:
                timed.setdefault(lane, {}).setdefault(key, []).append(value)
                took += 1
            else:
                reached += 1
        lines.append("share: lane %s, %s: %d files ran no Rust, %d reached it or were not recorded" % (
            lane, path.parent.name, took, reached))
        if seconds.get("run"):
            runs.add(str(seconds["run"]))
    for path in folders(rest_paths, SECONDS_FILE):
        seconds = document(path)
        if seconds.get("lane") != "release" or not isinstance(seconds.get("seconds"), dict):
            continue
        for key, value in parts.seconds_table(seconds["seconds"]).items():
            lane = next((lane for prefix, lane in REST_LANES if key.startswith(prefix)), None)
            if lane:
                timed.setdefault(lane, {}).setdefault(key, []).append(value)
        if seconds.get("run"):
            runs.add(str(seconds["run"]))
    share = {lane: {key: statistics.median(values) for key, values in sorted(table.items())}
             for lane, table in timed.items()}
    for lane in CORE_LANES:
        lines.append("share: lane %s takes %d files measured on the Python core" % (lane, len(share.get(lane, {}))))
    return share, lines, runs


def write_share(share: dict, runs: set, out) -> list:
    """`share` as scripts/test_parts.py's --seconds files, one for each lane, in `out`: what durations.yml hands to
    `test_parts.py --refresh-seconds` beside the release lane's own. Returns the files written."""
    folder = Path(out)
    folder.mkdir(parents=True, exist_ok=True)
    written = []
    for lane in CORE_LANES:
        if not share.get(lane):
            continue
        document = {"lane": lane, "python": sys.version.split()[0], "seconds": share[lane]}
        if len(runs) == 1:
            document["run"] = next(iter(runs))
        path = folder / ("python-share-%s.json" % lane)
        path.write_text(json.dumps(document, indent=1, sort_keys=True) + "\n", encoding="utf-8")
        written.append(path)
    return written


def parse_counts(text: str) -> dict:
    """--parts: `standard=7,advanced=7,proxy=4`, every lane named."""
    named = dict(item.split("=", 1) for item in text.split(",") if item.strip())
    unknown = sorted(set(named) - set(LANES))
    missing = sorted(set(LANES) - set(named))
    if unknown or missing:
        raise SystemExit("--parts names every lane of %s once (unknown: %s, missing: %s)" % (
            ", ".join(LANES), ", ".join(unknown) or "none", ", ".join(missing) or "none"))
    return {lane: int(value) for lane, value in named.items()}
