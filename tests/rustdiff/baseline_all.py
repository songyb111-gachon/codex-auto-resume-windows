"""The baseline in one command (RUSTIFY-DESIGN 5; seat r0base): every number of section 5 for v0.6.26 and for this tree's Rust
build, taken in interleaved rounds, with load recorded beside each. The tick-only mode drives the two guarded benchmarks
without starting host worlds, preserving wall rows and raw process CPU samples.

    python -X utf8 tests/rustdiff/baseline_all.py --out OUTDIR                  (the whole run: about an hour and a half)
    python -X utf8 tests/rustdiff/baseline_all.py --out OUTDIR --rounds 3 --hour-seconds 120 --hour-pairs 2 --no-abort   (a smoke)
    python -X utf8 tests/rustdiff/baseline_all.py --out OUTDIR --only sheet     (rewrite the sheet from OUTDIR's raw JSON)

Each ROUND (default 10), in an order that swaps every round:
    host      two starts of each engine's watcher (the C# host over car_core.dll; v0.6.26's Python watcher on the bundled 3.14.10)
              on a scratch tree each: process creation to the log's "watcher started" and to the first heartbeat; the first start
              of the round also reads the watcher's private memory, working set, handles and threads 10 s after "started"
    cli       five `bridge status` round trips, five MCP first replies (and five bare boots of the Python side: its floor)
    tick      `bench_reference.py tick` and `car-harness bench tick` on the same fixtures (10 / 100 / 1,000 waiting records)
    core      `car-harness bench host --runs 2` (car_start to the first snapshot, the bridge round trip in-process)
Then, once:
    hour      N watchers of each engine side by side for an hour (`--hour-pairs`, `--hour-seconds`), each sampled every minute: private
              commit, working set, handles, threads, CPU seconds after one hour. They run together so they share the PC's load
    soak      the 24-hour rows from a paired soak report (`--soak-report`, the Rust JSON; the reference's is `<name>-reference.json`);
              no soak is run here
    sizes     the raw bytes of both editions' car_core.dll and codex-auto-resume.exe, and the four release files of v0.6.26
              (`--v0626-dist`) and of this tree where `--tree-dist` names a folder of them
    abort     the same binaries built with `panic = "abort"` by environment variable in a target of its own (no profile is changed
              in the tree), and what each saves raw and deflated

Nothing real is touched: every scratch tree has its own home, Codex home, LOCALAPPDATA and private registry hive, the real engine is
off (CAR_NO_REAL_ENGINE and the other guards), the Python side runs behind refguard, no program of this PC's Codex is started, and no
process is signalled but the ones this script started. It reads the PC's load with GetSystemTimes and a process-name list only.
"""
from __future__ import annotations

import argparse
import ctypes
from ctypes import wintypes
import datetime
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import zlib

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import baseline_cli as cli  # noqa: E402
import baseline_common as common  # noqa: E402
import baseline_host as host  # noqa: E402
import baseline_memory as memory  # noqa: E402
import baseline_sheet as sheet  # noqa: E402
import baseline_sizes as sizes  # noqa: E402
import refpython  # noqa: E402
import soak  # noqa: E402
from bench_reference import tick_cpu_samples  # noqa: E402

ROOT = common.ROOT
ENGINES = ("python", "rust")
SAMPLE_AFTER_START = 10.0
BUSY_NAMES = ("cargo", "rustc", "link", "cl", "python", "pythonw", "csc", "msbuild", "node", "codex-auto-resume", "codexautoresume",
              "car-harness", "chatgpt", "codex")
GUARDS = {"CODEX_AUTO_RESUME_CODEX_EXE": "D:/car-no-codex/codex.exe", "CAR_NO_REAL_ENGINE": "1", "CAR_NO_REAL_POWER": "1",
          "CAR_NO_REAL_LAUNCH": "1", "CAR_NO_REAL_PROCESSES": "1", "CAR_NO_REAL_SECRETS": "1", "CAR_NO_REAL_NETWORK": "1"}


def git_bash() -> str:
    """Git's bash (what `tools/rustflags.sh` is written for), found beside the git on PATH; `bash` alone may be the WSL launcher
    in System32, which has no cargo and no `pwd -W`."""
    git = shutil.which("git")
    if git:
        for relative in (("bin", "bash.exe"), ("usr", "bin", "bash.exe")):
            found = Path(git).resolve().parent.parent.joinpath(*relative)
            if found.is_file():
                return str(found)
    return shutil.which("bash") or "bash"


def now_utc() -> str:
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def safe_environment() -> dict:
    """The environment of a program of ours started by this script: the guards on, no variable of the product's or a real
    Codex home's carried in."""
    found = {name: value for name, value in os.environ.items()
             if not name.upper().startswith(("CODEX_AUTO_RESUME", "CAR_NO_REAL", "CODEX_HOME"))}
    found.update(GUARDS)
    return found


# -------------------------------------------------------------------------------------------------------- the PC's load


class _Times(ctypes.Structure):
    _fields_ = [("idle", wintypes.FILETIME), ("kernel", wintypes.FILETIME), ("user", wintypes.FILETIME)]


class _Memory(ctypes.Structure):
    _fields_ = [("length", wintypes.DWORD), ("load", wintypes.DWORD), ("total", ctypes.c_ulonglong), ("free", ctypes.c_ulonglong),
                ("total_page", ctypes.c_ulonglong), ("free_page", ctypes.c_ulonglong), ("total_virtual", ctypes.c_ulonglong),
                ("free_virtual", ctypes.c_ulonglong), ("free_extended", ctypes.c_ulonglong)]


def _ticks(filetime) -> int:
    return (filetime.dwHighDateTime << 32) | filetime.dwLowDateTime


def cpu_percent(window: float = 0.5, pause=time.sleep) -> float:
    """How much of every logical CPU was busy during `window` seconds (GetSystemTimes: the machine's, with no process named)."""
    kernel = ctypes.WinDLL("kernel32")
    first, second = _Times(), _Times()
    kernel.GetSystemTimes(ctypes.byref(first.idle), ctypes.byref(first.kernel), ctypes.byref(first.user))
    pause(window)
    kernel.GetSystemTimes(ctypes.byref(second.idle), ctypes.byref(second.kernel), ctypes.byref(second.user))
    idle = _ticks(second.idle) - _ticks(first.idle)
    total = (_ticks(second.kernel) - _ticks(first.kernel)) + (_ticks(second.user) - _ticks(first.user))
    return round(100.0 * (total - idle) / total, 1) if total > 0 else 0.0


def memory_percent() -> float:
    status = _Memory()
    status.length = ctypes.sizeof(status)
    ctypes.WinDLL("kernel32").GlobalMemoryStatusEx(ctypes.byref(status))
    return float(status.load)


def process_names() -> str:
    """The file names of every running program, one per line (a Toolhelp snapshot: names only, no path, no command line, nothing
    is opened). `tasklist` hung for good on a loaded PC (2026-12-14), so no program is started for this."""
    kernel = soak._kernel()
    names = []
    snapshot = kernel.CreateToolhelp32Snapshot(0x2, 0)
    if snapshot in (None, -1, ctypes.c_void_p(-1).value):
        return ""
    try:
        entry = soak._Entry()
        entry.dwSize = ctypes.sizeof(entry)
        more = kernel.Process32FirstW(snapshot, ctypes.byref(entry))
        while more:
            names.append(entry.szExeFile)
            more = kernel.Process32NextW(snapshot, ctypes.byref(entry))
    finally:
        kernel.CloseHandle(snapshot)
    return "\n".join(names)


def busy_programs(listing: str | None = None) -> dict:
    """{program name: how many are running} for the names that mean work on this PC (a compiler, a build, a test run, a Codex);
    `listing` is the text of `process_names()`, for a test."""
    if listing is None:
        listing = process_names()
    counts = {}
    for line in listing.splitlines():
        name = line.strip().strip('"').lower()
        if name.endswith(".exe"):
            name = name[:-4]
        if name in BUSY_NAMES:
            counts[name] = counts.get(name, 0) + 1
    return counts


def read_load(label: str) -> dict:
    return {"label": label, "at": now_utc(), "cpu_percent": cpu_percent(), "memory_percent": memory_percent(),
            "busy": busy_programs(), "cpus": os.cpu_count()}


class Recorder:
    """The report being made: its raw data and the load readings, saved to the JSON after every step."""

    def __init__(self, found: dict, path: Path, say=lambda text: print(text, flush=True)):
        self.found, self.path, self.say = found, path, say

    def load(self, label: str) -> None:
        self.found["loads"].append(read_load(label))

    def save(self) -> None:
        common.write_report(self.path, self.found)

    def step(self, text: str) -> None:
        self.say("[%s] %s" % (time.strftime("%H:%M:%S"), text))


# ------------------------------------------------------------------------------------------------------- the scratch worlds


class Worlds:
    """One scratch tree per engine, kept for every round. The C# stand-ins and the host are compiled once and copied."""

    def __init__(self, core_dir: Path, reference: str | None, work: Path | None):
        self.core_dir, self.reference, self.work = Path(core_dir), reference, work
        self.tools = Path(tempfile.mkdtemp(prefix="car-baseline-tools-", dir=work))
        self.world_exe = soak.compile_world(self.tools)
        self.host_exe = soak.compile_host(self.tools) if (self.core_dir / "car_core.dll").is_file() else None
        self.made = {}
        self.bases = []

    def make(self, engine: str):
        """(world, base) of a fresh scratch tree for `engine`, the stand-in app open."""
        base = soak.long_path(tempfile.mkdtemp(prefix="car-baseline-", dir=self.work))
        self.bases.append(base)
        source = None
        if engine == "python":
            from rustdiff.reference import raw
            source = raw(common.reference_tag(self.reference))
        elif self.host_exe is None:
            raise SystemExit("no car_core.dll in %s: build it (cargo build --release --locked in src/rust/) or name --core-dir"
                             % self.core_dir)
        world = host.GuardedWorld(base, engine, self.core_dir, source)
        world.install_stand_ins(self.world_exe)
        if engine == "rust":
            world.install_rust(self.host_exe)
        if not world.app_open():
            world.end_all()
            raise SystemExit("the stand-in app did not start")
        return world, base

    def open(self, engines=ENGINES) -> None:
        for engine in engines:
            world, base = self.make(engine)
            self.made[engine] = (world, base, soak.State(world))

    def close(self) -> list:
        left = []
        for world, _base, _state in self.made.values():
            left += world.end_all()
        self.made = {}
        for base in self.bases + [self.tools]:
            shutil.rmtree(base, ignore_errors=True)
        return left


def start_and_sample(world, state, first: float, limit: float = 90.0, stop_seconds: float = 60.0, pause=time.sleep,
                     clock=time.perf_counter) -> dict:
    """`baseline_host.one_start` plus the memory reading: the marks as baseline_host reads them, then (the process still up) a
    sample `first` seconds after the log said the watcher started, then the stop. {"started", "heartbeat", "exit_code",
    "sample": reading or None}."""
    offset = host.log_size(world)
    wall0 = time.time()
    t0 = clock()
    process = world.start_watcher()
    marks = host.watch_marks(world, state, process, t0, offset, wall0, limit)
    taken = None
    if marks["started"] is not None and process.poll() is None:
        remaining = marks["started"] + first - (clock() - t0)
        if remaining > 0:
            pause(remaining)
        taken = memory.sample(process.pid, t0 + marks["started"])
    ended = process.poll()
    if ended is None:
        world.signal_stop()
        try:
            process.wait(timeout=stop_seconds)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
    marks["exit_code"] = process.returncode if ended is None else ended
    marks["sample"] = taken
    return marks


# ------------------------------------------------------------------------------------------------------------ the rounds


def order_of(number: int) -> tuple:
    """The engines' order in round `number` (0-based): swapped every round, so neither side always runs first."""
    return ENGINES if number % 2 == 0 else tuple(reversed(ENGINES))


def host_round(worlds: Worlds, found: dict, number: int, starts: int, first: float) -> None:
    for engine in order_of(number):
        world, _base, state = worlds.made[engine]
        for each in range(starts):
            marks = start_and_sample(world, state, first) if each == 0 else host.one_start(world, state, 90.0, 60.0)
            for mark in ("started", "heartbeat"):
                found["host"][engine][mark] += [marks[mark]] if marks[mark] is not None else []
                found["host"][engine]["unseen_" + mark] += 0 if marks[mark] is not None else 1
            if marks.get("sample"):
                found["memory_start"][engine].append(marks["sample"])


class CommandLine:
    """The command line's two timings (and the Python floor) for both engines, on scratch homes."""

    def __init__(self, exe: Path, reference: str | None):
        self.base = Path(tempfile.mkdtemp(prefix="car-baseline-cli-"))
        self.exe = Path(exe)
        self.commands, self.environments = {}, {}
        from rustdiff import reference as ref
        home = self.base / "rust"
        home.mkdir()
        self.commands["rust"] = cli.rust_commands(self.exe, home)
        self.environments["rust"] = common.scratch_environment(self.base / "rust-pc")
        pyhome = self.base / "python"
        pyhome.mkdir()
        python, source = cli.python_commands(pyhome, common.reference_tag(reference))
        (self.base / "python-pc" / "profile").mkdir(parents=True, exist_ok=True)
        self.commands["python"] = python
        self.environments["python"] = ref.scratch_environment(self.base / "python-pc" / "profile", PYTHONPATH=str(source),
                                                              **common.guards(self.base / "python-pc"))

    def run(self, engine: str, name: str) -> float:
        return cli.RUNNERS[name](self.commands[engine][name], self.environments[engine], self.base) * 1000.0

    def close(self) -> None:
        shutil.rmtree(self.base, ignore_errors=True)


def cli_round(lines: CommandLine, found: dict, number: int, runs: int) -> None:
    for engine in order_of(number):
        for name in lines.commands[engine]:
            for _ in range(runs):
                found["cli"][engine].setdefault(name, []).append(lines.run(engine, name))


def run_tool(arguments: list, cwd: Path, timeout: float = 3 * 3600, environment=None) -> subprocess.CompletedProcess:
    done = subprocess.run(arguments, cwd=str(cwd), env=environment or safe_environment(), capture_output=True, encoding="utf-8", errors="replace",
                          creationflags=common.NO_WINDOW, stdin=subprocess.DEVNULL, timeout=timeout)
    if done.returncode != 0:
        raise RuntimeError("%s ended %d:\n%s%s" % (" ".join(arguments[:4]), done.returncode, done.stdout[-1500:], done.stderr[-1500:]))
    return done


def tick_plans(options) -> list:
    """(records, samples, warmup, budget) of each tick run in a round: the small sizes together, then the big ones (a tick of 1,000
    waiting records takes minutes on both sides, so a round takes one sample of it and no warm-up; ten rounds give ten)."""
    plans = []
    if options.records:
        plans.append((options.records, options.tick_samples, options.tick_warmup, options.tick_budget))
    if options.big_records:
        plans.append((options.big_records, options.big_samples, options.big_warmup, 1.0))
    return plans


def tick_round(options, found: dict, number: int, scratch: Path) -> None:
    this = {engine: [] for engine in ENGINES}
    cpu = {engine: [] for engine in ENGINES}
    world = "stale-path-control" if options.stale_path_control else "corrected"
    if found["tick"] and found.get("tick_world") != world:
        raise RuntimeError("tick report belongs to another or unlabelled fixture world")
    for engine in order_of(number):
        for step, (records, samples, warmup, budget) in enumerate(tick_plans(options)):
            target = scratch / ("tick-%s-%d-%d.json" % (engine, number, step))
            common_arguments = ["--fixtures", str(options.fixtures), "--records", records, "--samples", str(samples),
                                "--warmup", str(warmup), "--budget", str(budget), "--json", str(target)]
            if options.stale_path_control:
                common_arguments.append("--stale-path-control")
            profile = scratch / f"profile-{engine}-{number}-{step}"
            profile.mkdir()
            env = common.scratch_environment(profile)
            env.update(GUARDS)
            env.pop("CI", None)
            load_before = read_load(f"tick {number + 1} {engine} {records} before")
            if engine == "python":
                done = run_tool([sys.executable, "-X", "utf8", str(HERE / "bench_reference.py"), "tick"] + common_arguments
                                + (["--reference", options.reference] if options.reference else []), ROOT, environment=env)
            else:
                done = run_tool([str(options.harness), "bench", "tick"] + common_arguments, ROOT, environment=env)
            load_after = read_load(f"tick {number + 1} {engine} {records} after")
            rows = json.loads(target.read_text(encoding="utf-8"))["rows"]
            cpu[engine] += tick_cpu_samples(done.stdout, rows, world, load_before, load_after)
            this[engine] += rows
    found["tick_world"] = world
    found["tick"].append(this)
    found.setdefault("tick_cpu", []).append(cpu)


def core_round(options, found: dict, scratch: Path) -> None:
    target = scratch / "core.json"
    run_tool([str(options.harness), "bench", "host", "--runs", "2", "--bridge-calls", "200", "--json", str(target)], ROOT)
    report = json.loads(target.read_text(encoding="utf-8"))
    found["core"].append({"profile": report.get("profile"), "rows": core_rows(report)})


def core_rows(report: dict) -> dict:
    """{"surfaces": ms, "start": ms, "bridge_p50": ms} of one `bench host` report (the medians over its runs)."""
    rows = {}
    for row in report.get("rows") or []:
        measure = row.get("measure")
        if measure in ("surfaces", "start"):
            rows[measure] = row.get("p50")
        elif measure == "bridge":
            rows["bridge_p50"] = row.get("p50")
    return rows


# ------------------------------------------------------------------------------------------------------------- the hour


def hour_run(worlds: Worlds, pairs: int, after: float, every: float, first: float, say=lambda text: print(text, flush=True), clock=time.perf_counter,
             pause=time.sleep) -> dict:
    """`pairs` watchers of each engine at once for `after` seconds: {engine: [series of readings]}. Each watcher is on a scratch
    tree of its own; a reading is `memory.sample`'s (private, working set, handles, threads, CPU seconds, children, t)."""
    series = {engine: [] for engine in ENGINES}
    running = []
    try:
        for number in range(pairs):
            for engine in order_of(number):
                world, _base = worlds.make(engine)
                offset = host.log_size(world)
                process = world.start_watcher()
                if memory.wait_started(world, offset) is None:
                    raise SystemExit("a %s watcher did not start (exit %s)" % (engine, process.poll()))
                running.append({"engine": engine, "world": world, "process": process, "since": clock(), "readings": [],
                                "ended": None})
        moments = [first]
        while moments[-1] + every < after:
            moments.append(moments[-1] + every)
        moments.append(max(after, first))
        for moment in dict.fromkeys(moments):
            for each in running:
                while clock() - each["since"] < moment:
                    pause(min(1.0, max(0.0, moment - (clock() - each["since"]))))
                reading = memory.sample(each["process"].pid, each["since"])
                if reading is None:
                    each["ended"] = each["process"].poll()
                else:
                    each["readings"].append(reading)
            if moment == moments[0] or int(moment) % 600 == 0:
                say("hour run: %.0f s" % moment)
    finally:
        left = []
        for each in running:
            if each["process"].poll() is None:
                each["world"].signal_stop()
        for each in running:
            try:
                each["process"].wait(timeout=60)
            except subprocess.TimeoutExpired:
                each["process"].kill()
            left += each["world"].end_all()
    for each in running:
        series[each["engine"]].append(each["readings"])
    series["ended_early"] = [each["ended"] for each in running if each["ended"] is not None]
    series["left_running"] = left
    return series


# -------------------------------------------------------------------------------------------------- soak, sizes and abort


def read_soak(rust_report: Path) -> dict:
    """The 24-hour rows of a paired soak report: `rust_report` (the Rust run) and the `-reference` file beside it (v0.6.26's)."""
    rust_report = Path(rust_report)
    reference = rust_report.with_name(rust_report.stem + "-reference.json")
    found = {"run": rust_report.stem, "rust": sheet.soak_rows(json.loads(rust_report.read_text(encoding="utf-8")))}
    if reference.is_file():
        found["python"] = sheet.soak_rows(json.loads(reference.read_text(encoding="utf-8")))
    return found


def deflated(path: Path) -> int | None:
    try:
        return len(zlib.compress(path.read_bytes(), 9))
    except OSError:
        return None


def read_sizes(standard_dir: Path, advanced_dir: Path, v0626_dist: Path | None, tree_dist: Path | None) -> dict:
    found = {"binaries": sizes.binaries(standard_dir, advanced_dir), "archives": {}}
    if v0626_dist and Path(v0626_dist).is_dir():
        found["archives"]["v0626"] = sizes.archives(Path(v0626_dist))
    if tree_dist and Path(tree_dist).is_dir():
        found["archives"]["tree"] = sizes.archives(Path(tree_dist))
    return found


def build_abort(target: Path, say=lambda text: print(text, flush=True)) -> dict:
    """The release binaries of both workspaces built with `panic = "abort"`, in `target` (a folder of its own), by environment
    variable: no profile of the tree changes. {"standard": dir, "advanced": dir} of the built files."""
    out = {}
    for edition, folder in (("standard", "rust"), ("advanced", os.path.join("advanced", "rust"))):
        workspace = ROOT / "src" / folder
        into = Path(target) / edition
        environment = safe_environment()
        environment.update(CARGO_TARGET_DIR=str(into), CARGO_PROFILE_RELEASE_PANIC="abort", CARGO_BUILD_JOBS="4")
        say("building the %s workspace with panic = abort into %s" % (edition, into))
        done = subprocess.run([git_bash(), "-c", ". tools/rustflags.sh release && cargo build --release --locked"], cwd=str(workspace),
                              env=environment, capture_output=True, encoding="utf-8", errors="replace",
                              creationflags=common.NO_WINDOW, stdin=subprocess.DEVNULL, timeout=3 * 3600)
        if done.returncode != 0:
            raise RuntimeError("the abort build of %s failed:\n%s" % (edition, (done.stdout + done.stderr)[-2000:]))
        out[edition] = into / "release"
    return out


def abort_savings(unwind_dirs: dict, abort_dirs: dict) -> dict:
    """{"files": {"standard car_core.dll": {"unwind", "abort", "unwind_deflated", "abort_deflated"}, ...}}: the bytes of each binary
    as the tree's own release build wrote it and as the abort build did, raw and deflated (zlib 9: what a zip of it holds)."""
    files = {}
    for edition in ("standard", "advanced"):
        for name in sizes.BINARIES:
            before, after = Path(unwind_dirs[edition]) / name, Path(abort_dirs[edition]) / name
            files["%s %s" % (edition, name)] = {
                "unwind": sizes.file_size(before), "abort": sizes.file_size(after),
                "unwind_deflated": deflated(before), "abort_deflated": deflated(after)}
    return {"files": files, "note": "same compiler, same flags (tools/rustflags.sh release), CARGO_PROFILE_RELEASE_PANIC=abort "
                                    "and a target of its own; nothing in the tree is changed"}


# -------------------------------------------------------------------------------------------------------------- the run


def git_head() -> str:
    done = subprocess.run(["git", "rev-parse", "--short=9", "HEAD"], cwd=str(ROOT), capture_output=True, encoding="utf-8",
                          creationflags=common.NO_WINDOW)
    return done.stdout.strip() or "?"


def empty_report(options) -> dict:
    return {"schema": sheet.SCHEMA, "taken_utc": now_utc(), "commit": git_head(), "reference": common.reference_tag(options.reference),
            "python_version": refpython.version(), "machine": "%d logical CPUs, %s" % (os.cpu_count(), os.environ.get("PROCESSOR_IDENTIFIER", "?")),
            "rounds": options.rounds, "loads": [], "host": {engine: {"started": [], "heartbeat": [], "unseen_started": 0,
                                                                    "unseen_heartbeat": 0} for engine in ENGINES},
            "memory_start": {engine: [] for engine in ENGINES}, "cli": {engine: {} for engine in ENGINES}, "tick": [], "core": [],
            "memory_hour": {}, "soak": None, "sizes": None, "abort": None, "notes": [],
            "raw_name": Path(options.out).name + "/baseline.json"}


def take_rounds(options, recorder: Recorder) -> None:
    found = recorder.found
    scratch = Path(tempfile.mkdtemp(prefix="car-baseline-rounds-"))
    worlds, lines = Worlds(options.core_dir, options.reference, None), None
    try:
        recorder.step("building the two scratch trees and the command lines")
        worlds.open()
        lines = CommandLine(options.exe, options.reference)
        recorder.step("warm-up: two starts of each watcher, three runs of each command")
        for engine in ENGINES:
            world, _base, state = worlds.made[engine]
            for _ in range(options.warmup):
                host.one_start(world, state, 90.0, 60.0)
        for engine in ENGINES:
            for name in lines.commands[engine]:
                for _ in range(3):
                    lines.run(engine, name)
        for number in range(options.rounds):
            recorder.step("round %d of %d (order %s)" % (number + 1, options.rounds, "/".join(order_of(number))))
            recorder.load("round %d, before the host starts" % (number + 1))
            host_round(worlds, found, number, options.starts, SAMPLE_AFTER_START)
            recorder.load("round %d, before the command line" % (number + 1))
            cli_round(lines, found, number, options.cli_runs)
            recorder.load("round %d, before the ticks" % (number + 1))
            tick_round(options, found, number, scratch)
            core_round(options, found, scratch)
            recorder.load("round %d, end" % (number + 1))
            recorder.save()
    finally:
        left = worlds.close()
        if lines is not None:
            lines.close()
        shutil.rmtree(scratch, ignore_errors=True)
        if left:
            found["notes"].append("PROCESSES LEFT RUNNING after the rounds: %s" % (left,))


def make_fixtures(options, recorder: Recorder) -> None:
    fixtures = Path(options.fixtures)
    wanted = [int(each) for each in (options.records + "," + options.big_records).split(",") if each]
    if all((fixtures / ("records-%d" % each) / "fixture.json").is_file() for each in wanted):
        recorder.step("fixtures exist in %s: reused, not rebuilt" % fixtures)
        return
    recorder.step("the reference makes the tick fixtures in %s" % fixtures)
    run_tool([sys.executable, "-X", "utf8", str(HERE / "bench_reference.py"), "fixtures", "--out", str(fixtures), "--records",
              ",".join(each for each in (options.records, options.big_records) if each)] + (["--reference", options.reference] if options.reference else []), ROOT)


def take_tick_rounds(options, recorder: Recorder) -> None:
    """Tick-only measurement avoids constructing any host, GUI or process world."""
    with tempfile.TemporaryDirectory(prefix="car-v0629-tick-rounds-") as temporary:
        scratch = Path(temporary)
        for number in range(options.rounds):
            recorder.step(f"tick round {number + 1} of {options.rounds}")
            tick_round(options, recorder.found, number, scratch)
            recorder.save()


def build_release(recorder: Recorder) -> None:
    for folder in ("rust", os.path.join("advanced", "rust")):
        recorder.step("cargo build --release --locked in %s" % folder)
        done = subprocess.run([git_bash(), "-c", ". tools/rustflags.sh release && cargo build --release --locked"],
                              cwd=str(ROOT / "src" / folder), env=safe_environment(), capture_output=True, encoding="utf-8",
                              errors="replace", creationflags=common.NO_WINDOW, stdin=subprocess.DEVNULL, timeout=3 * 3600)
        if done.returncode != 0:
            raise SystemExit("the build of %s failed:\n%s" % (folder, (done.stdout + done.stderr)[-2000:]))


def parse(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--out", required=True, help="the folder of the raw JSON (baseline.json), the sheet (BASELINE.md) and the fixtures")
    parser.add_argument("--rounds", type=int, default=10)
    parser.add_argument("--starts", type=int, default=2, help="host starts per engine per round (default 2: 20 over ten rounds)")
    parser.add_argument("--cli-runs", type=int, default=5, help="runs of each command per engine per round (default 5: 50 over ten rounds)")
    parser.add_argument("--warmup", type=int, default=2, help="host starts per engine before the rounds, not counted")
    parser.add_argument("--records", default="10,100", help="waiting-record sizes timed with --tick-samples per round")
    parser.add_argument("--big-records", default="1000", help="sizes timed with --big-samples per round (a tick takes minutes)")
    parser.add_argument("--big-samples", type=int, default=1)
    parser.add_argument("--big-warmup", type=int, default=0)
    parser.add_argument("--fixtures", default=None, help="the tick fixtures (default: OUT/fixtures); made by the reference once, never rebuilt")
    parser.add_argument("--tick-samples", type=int, default=30)
    parser.add_argument("--tick-warmup", type=int, default=3)
    parser.add_argument("--tick-budget", type=float, default=30.0, help="seconds per size per side per round")
    parser.add_argument("--hour-pairs", type=int, default=10, help="watchers of each engine in the hour run (default 10)")
    parser.add_argument("--hour-seconds", type=float, default=3600.0)
    parser.add_argument("--hour-every", type=float, default=60.0)
    parser.add_argument("--core-dir", default=str(ROOT / "src" / "rust" / "target" / "release"))
    parser.add_argument("--advanced-dir", default=str(ROOT / "src" / "advanced" / "rust" / "target" / "release"))
    parser.add_argument("--exe", default=None, help="codex-auto-resume.exe (default: in --core-dir)")
    parser.add_argument("--harness", default=None, help="car-harness.exe (default: in --core-dir)")
    parser.add_argument("--reference", default=None, help="the reference tag (default v0.6.26)")
    parser.add_argument("--soak-report", default=None, help="the Rust 24-hour soak JSON of a paired run (its -reference.json is beside it)")
    parser.add_argument("--v0626-dist", default=str(ROOT.parent / "plans" / "v0626-candidate-3"))
    parser.add_argument("--tree-dist", default=None, help="a folder with this tree's four release files, if they were built")
    parser.add_argument("--abort-target", default=None, help="where the panic = abort build goes (default: beside the Rust target)")
    parser.add_argument("--no-abort", action="store_true")
    parser.add_argument("--build", action="store_true", help="build both workspaces' release first")
    parser.add_argument("--note", action="append", default=[], help="a line for the sheet's notes (kept in the raw JSON; repeatable)")
    parser.add_argument("--only", choices=("all", "rounds", "tick", "hour", "soak", "sizes", "abort", "sheet"), default="all",
                        help="take one part and add it to the raw JSON already in --out (sheet: only rewrite the sheet)")
    parser.add_argument("--stale-path-control", action="store_true", help="label and reproduce stale rollout paths in tick-only runs")
    options = parser.parse_args(argv)
    if options.stale_path_control and options.only != "tick":
        parser.error("--stale-path-control requires --only tick and a separate output folder")
    options.out = Path(options.out)
    options.fixtures = Path(options.fixtures) if options.fixtures else options.out / "fixtures"
    options.exe = Path(options.exe) if options.exe else Path(options.core_dir) / "codex-auto-resume.exe"
    options.harness = Path(options.harness) if options.harness else Path(options.core_dir) / "car-harness.exe"
    return options


def main(argv=None) -> int:
    options = parse(argv)
    if common.is_real_home(options.out):
        raise SystemExit("--out names the real install or the real Codex home")
    options.out.mkdir(parents=True, exist_ok=True)
    raw = options.out / "baseline.json"
    found = json.loads(raw.read_text(encoding="utf-8")) if options.only != "all" and raw.is_file() else empty_report(options)
    recorder = Recorder(found, raw)
    want = lambda part: options.only in ("all", part)  # noqa: E731
    if options.only != "sheet":
        if options.build:
            if options.only == "tick":
                run_tool(["cargo", "build", "--release", "--locked", "--offline", "-j", "3", "-p", "car-harness", "--bin", "car-harness"], ROOT / "src" / "rust")
            else:
                build_release(recorder)
        if options.only == "tick":
            if not options.harness.is_file():
                raise SystemExit("car-harness is missing: build it before timing")
            found["rounds"] = options.rounds
            found["commit"], found["taken_utc"] = git_head(), now_utc()
            make_fixtures(options, recorder)
            take_tick_rounds(options, recorder)
            return 0
        for needed in (options.harness, options.exe, Path(options.core_dir) / "car_core.dll"):
            if (want("rounds") or want("hour")) and not Path(needed).is_file():
                raise SystemExit("%s is missing: build the release (--build) or name --core-dir" % needed)
        recorder.load("start")
        if want("rounds"):
            found["rounds"] = options.rounds
            found["commit"], found["taken_utc"] = git_head(), now_utc()
            make_fixtures(options, recorder)
            take_rounds(options, recorder)
        if want("hour"):
            recorder.step("the hour run: %d watchers of each engine, %.0f s" % (options.hour_pairs, options.hour_seconds))
            recorder.load("before the hour run")
            worlds = Worlds(options.core_dir, options.reference, None)
            try:
                found["memory_hour"] = hour_run(worlds, options.hour_pairs, options.hour_seconds, options.hour_every, SAMPLE_AFTER_START,
                                                recorder.step)
            finally:
                left = worlds.close()
            recorder.load("after the hour run")
            if left or found["memory_hour"].get("left_running"):
                found["notes"].append("PROCESSES LEFT RUNNING after the hour run: %s" % (left or found["memory_hour"]["left_running"],))
            recorder.save()
        if want("soak") and options.soak_report:
            found["soak"] = read_soak(Path(options.soak_report))
        if want("sizes"):
            found["sizes"] = read_sizes(Path(options.core_dir), Path(options.advanced_dir), Path(options.v0626_dist) if options.v0626_dist else None,
                                        Path(options.tree_dist) if options.tree_dist else None)
        if want("abort") and not options.no_abort:
            target = Path(options.abort_target) if options.abort_target else Path(options.core_dir).parent / "abort-profile-target"
            recorder.load("before the abort build")
            built = build_abort(target, recorder.step)
            found["abort"] = abort_savings({"standard": Path(options.core_dir), "advanced": Path(options.advanced_dir)}, built)
            recorder.load("after the abort build")
            shutil.rmtree(target, ignore_errors=True)
        recorder.load("end")
        recorder.save()
    if options.note:
        found["notes"] += [each for each in options.note if each not in found["notes"]]
        recorder.save()
    (options.out / "BASELINE.md").write_text(sheet.sheet(found), encoding="utf-8")
    print(sheet.sheet(found))
    return 0


if __name__ == "__main__":
    sys.exit(main())
