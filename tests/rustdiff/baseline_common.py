"""What the stage-4 baseline tools share (RUSTIFY-DESIGN 3.3 and 5, seat R0): the statistics, the table, the scratch
environment of a program we start, and the report file. Not a test module and not a diff: `run.py` never loads it.

The tools that use it (each prints one table and, with `--json`, writes the numbers):

    baseline_host.py     host start: process start -> the watcher's first words and first heartbeat, N starts
    baseline_cli.py      the command line: `bridge status` round trip, the MCP server's first reply, N runs
    baseline_memory.py   private memory after start and after a given time, from GetProcessMemoryInfo of OUR child
    baseline_sizes.py    raw bytes of the binaries and the four files rust_release.py makes; v0.6.26's side built offline
    bench_reference.py   v0.6.26's Engine.tick on the fixtures `car-harness bench tick` times (the Rust side)

Every one runs on a scratch home and a stand-in Codex; none starts the real codex.exe or the ChatGPT/Codex app, reads the
real CODEX_HOME or %USERPROFILE%\\.codex-auto-resume, writes the real registry, or reaches the network. A Python reader of
a process uses ctypes on the processes THIS script started (`soak.sample_process`) and no other.
"""
from __future__ import annotations

import json
import math
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
for _folder in (str(ROOT / "tests"), str(ROOT / "src")):
    if _folder not in sys.path:
        sys.path.insert(0, _folder)

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
# The reference of every baseline: the v0.6.26 FINAL tag (the brief); CODEX_AR_REFERENCE or --reference name another.
REFERENCE = "v0.6.26"
# Where no codex.exe is: every Rust run names it as the engine, so discovery ends before any candidate is asked.
MISSING_CODEX = "no-codex-here\\codex.exe"
MIB = 1024 * 1024


def reference_tag(named: str | None = None) -> str:
    return named or os.environ.get("CODEX_AR_REFERENCE") or REFERENCE


def percentile(values, percent: float):
    """Nearest rank, as `bench_reference.percentile` and car-harness's `bench::percentile`: the value at
    ceil(percent / 100 * n) of the sorted list; 0 for none."""
    ordered = sorted(values)
    if not ordered:
        return 0
    rank = max(1, math.ceil(percent / 100.0 * len(ordered)))
    return ordered[min(rank, len(ordered)) - 1]


def summary(values) -> dict:
    """{"n", "median", "p90", "min", "max"} of `values`: the median is the nearest-rank p50, the same rule as the bench."""
    values = list(values)
    return {"n": len(values), "median": percentile(values, 50), "p90": percentile(values, 90),
            "min": min(values) if values else 0, "max": max(values) if values else 0}


def mib(size) -> str:
    return "-" if size is None else "%.2f MiB" % (size / MIB)


def table(title: str, header: list, rows: list) -> str:
    """A text table: `title`, the header, one line per row, columns as wide as their widest cell."""
    cells = [[str(cell) for cell in row] for row in [header] + rows]
    widths = [max(len(row[column]) for row in cells) for column in range(len(header))]
    lines = [title]
    for number, row in enumerate(cells):
        lines.append("  ".join(cell.ljust(widths[column]) if column == 0 else cell.rjust(widths[column])
                               for column, cell in enumerate(row)).rstrip())
        if number == 0:
            lines.append("  ".join("-" * width for width in widths))
    return "\n".join(lines)


def write_report(path, found: dict) -> None:
    """The numbers, as JSON, where `--json` says (never inside the repository's tracked files by default)."""
    Path(path).write_text(json.dumps(found, indent=1), encoding="utf-8")


def guards(base: Path) -> dict:
    """What keeps this PC's per-user state out of reach of a program of ours (seat corefix, shim.stub_environment): the
    registry is a private hive in `base`, no toast is shown, no Desktop pipe is opened, no engine is found, and the Desktop
    folder is the scratch tree's. A program that registers a protocol handler, a Run value or a Start-menu entry does it
    there, never in HKCU. Every program of ours gets these, the Python reference's included."""
    return {"CAR_NO_REAL_REGISTRY": str(base / "registry"), "CAR_NO_REAL_TOAST": str(base / "toasts.txt"),
            "CAR_NO_REAL_IPC": "1", "CAR_NO_REAL_ENGINE": "1", "CODEX_AUTO_RESUME_DESKTOP": str(base / "Desktop")}


def scratch_environment(base: Path, extra: dict | None = None) -> dict:
    """The environment of a program of ours on a scratch PC at `base`: every home variable inside it, no real engine,
    a Codex path where nothing is, the power-action guard on, and no variable of the product's or the shim's that would
    point somewhere else."""
    environment = {name: value for name, value in os.environ.items()
                   if not name.upper().startswith(("CODEX_AUTO_RESUME", "CAR_CORE", "CODEX_AR_", "CODEX_HOME"))}
    profile = base / "profile"
    local = base / "local"
    codex = base / "codex"
    for folder in (profile, local, codex):
        folder.mkdir(parents=True, exist_ok=True)
    environment.update(USERPROFILE=str(profile), HOME=str(profile), LOCALAPPDATA=str(local), APPDATA=str(local),
                       CODEX_HOME=str(codex), CAR_NO_REAL_ENGINE="1", CAR_NO_POWER_ACTION="1",
                       CODEX_AUTO_RESUME_CODEX_EXE=str(base / MISSING_CODEX))
    environment.update(guards(base))
    environment.update(extra or {})
    return environment


def is_real_home(path) -> bool:
    """Whether `path` is the real install or the real Codex home - which no tool may be pointed at."""
    real = [Path(os.environ.get("USERPROFILE", "")) / ".codex-auto-resume", Path(os.environ.get("USERPROFILE", "")) / ".codex"]
    resolved = Path(os.path.realpath(str(path)))
    return any(str(entry) != "." and (resolved == Path(os.path.realpath(str(entry)))
                                      or Path(os.path.realpath(str(entry))) in resolved.parents) for entry in real)
