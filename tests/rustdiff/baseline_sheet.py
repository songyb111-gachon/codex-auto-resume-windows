"""The baseline sheet: what `baseline_all.py` takes, turned into numbers a person compares - the
spread of each measure over its repetitions, the 24-hour soak's rows from a paired report, and the markdown sheet. No process
is started here and nothing is measured: every function takes data and returns data or text, so a test holds each rule.

A repetition is one of the rounds `baseline_all.py` makes (v0.6.26 and Rust interleaved, the order swapped every round); the
spread of a measure is its median and its 10th-90th percentile over every sample of every round (nearest rank, the rule of
`baseline_common.percentile`), with the smallest and the largest. A tick's rows are percentiles already, so its spread is that of
the per-round p50 and p99 (the median of the rounds' p50s, the range of the rounds' p99s), not a percentile of percentiles.
"""
from __future__ import annotations

import statistics

import baseline_common as common

SCHEMA = "car-baseline/1"
MIB = common.MIB

# Targets that can be checked against the baseline.
GOALS = {
    "host start median (s)": 0.9,
    "bridge status median (ms)": 50.0,
    "private after 1 h (MiB)": 9.0,
    "car_core.dll (MiB)": 6.0,
    "codex-auto-resume.exe (MiB)": 6.0,
}


def spread(values) -> dict:
    """{"n", "median", "p10", "p90", "min", "max"} of the numbers in `values` (empty: n 0 and zeros)."""
    values = [float(each) for each in values if each is not None]
    return {"n": len(values), "median": common.percentile(values, 50), "p10": common.percentile(values, 10),
            "p90": common.percentile(values, 90), "min": min(values) if values else 0, "max": max(values) if values else 0}


def ratio(reference: float, rust: float):
    """How many times `rust` is `reference` (reference / rust), None where either is missing or `rust` is 0."""
    if not reference or not rust:
        return None
    return reference / rust


def cell(found: dict, scale: float = 1.0, digits: int = 1) -> str:
    """'median (p10-p90, n)' of a `spread`, scaled; '-' where there was nothing."""
    if not found or not found.get("n"):
        return "-"
    return "%.*f (%.*f-%.*f, n=%d)" % (digits, found["median"] * scale, digits, found["p10"] * scale, digits,
                                      found["p90"] * scale, found["n"])


def times(found) -> str:
    return "-" if found is None else ("%.1fx" % found)


# ------------------------------------------------------------------------------------------------------ the rounds


def rounds_summary(found: dict) -> dict:
    """The spreads of everything the rounds took, from `found` (a `baseline_all` report). Each is {"python": spread,
    "rust": spread}; missing sections give an empty dict."""
    summary = {}
    host = found.get("host") or {}
    for mark in ("started", "heartbeat"):
        summary["host " + mark] = {engine: spread(host.get(engine, {}).get(mark, [])) for engine in ("python", "rust")}
    cli = found.get("cli") or {}
    for name in ("bridge", "mcp", "boot"):
        summary["cli " + name] = {engine: spread(cli.get(engine, {}).get(name, [])) for engine in ("python", "rust")}
    memory = found.get("memory_start") or {}
    for engine in ("python", "rust"):
        samples = memory.get(engine, [])
        for key in ("private", "working_set", "handles", "threads"):
            summary.setdefault("start " + key, {})[engine] = spread([each[key] for each in samples])
    hour = found.get("memory_hour") or {}
    for engine in ("python", "rust"):
        last = [series[-1] for series in hour.get(engine, []) if series]
        for key in ("private", "working_set", "handles", "threads", "cpu_seconds"):
            summary.setdefault("hour " + key, {})[engine] = spread([each[key] for each in last])
    core = found.get("core") or []
    for mark in ("surfaces", "start"):
        summary["core " + mark] = {"rust": spread([each["rows"][mark] for each in core if mark in each.get("rows", {})])}
    summary["core bridge"] = {"rust": spread([each["rows"]["bridge_p50"] for each in core if "bridge_p50" in each.get("rows", {})])}
    return summary


def tick_summary(found: dict) -> list:
    """One entry per tick size: {"records", "python": {"p50": spread, "p99": spread, "samples": [per round]}, "rust": {... plus
    "allocs", "alloc_bytes"}} from the per-round rows, in the order the sizes first appear."""
    sizes, per_round = [], found.get("tick") or []
    for each in per_round:
        for engine in ("python", "rust"):
            for row in each.get(engine, []):
                if row["records"] not in sizes:
                    sizes.append(row["records"])
    out = []
    for size in sizes:
        entry = {"records": size}
        for engine in ("python", "rust"):
            rows = [row for each in per_round for row in each.get(engine, []) if row["records"] == size]
            side = {"p50": spread([row["p50"] for row in rows]), "p99": spread([row["p99"] for row in rows]),
                    "samples": [row["samples"] for row in rows]}
            if engine == "rust":
                side["allocs"] = spread([row["allocs"] for row in rows])
                side["alloc_bytes"] = spread([row["alloc_bytes"] for row in rows])
            entry[engine] = side
        out.append(entry)
    return out


# ----------------------------------------------------------------------------------------------------------- the soak


def soak_rows(report: dict, total_seconds: float | None = None) -> dict:
    """The rows of one 24-hour soak report (`soak.py`'s JSON): samples, private at the first sample and the last, the medians
    of the reference window and the last window and their rise, the slope in bytes per day, handles and threads (min, max),
    CPU seconds in total, per hour and per answered event."""
    import soak
    samples = report.get("samples") or []
    seconds = total_seconds or (samples[-1]["t"] if samples else 0.0)
    answered = [each for each in report.get("events") or [] if each.get("ok")]
    memory = soak.memory_verdict(samples, seconds, soak.first_recovery_answered(report.get("events"))) if samples else {}
    first, last = (samples[0], samples[-1]) if samples else ({}, {})
    cpu = last.get("cpu_seconds") or 0.0
    return {"engine": report.get("engine"), "hours": report.get("hours"), "samples": len(samples),
            "first_private": first.get("private"), "last_private": last.get("private"),
            "reference_window_median": memory.get("reference_median_private"), "last_window_median": memory.get("last_median_private"),
            "rise": memory.get("rise"), "slope_bytes_per_day": memory.get("slope_bytes_per_day"),
            "handles_min": min((each["handles"] for each in samples), default=None),
            "handles_max": max((each["handles"] for each in samples), default=None),
            "threads_min": min((each["threads"] for each in samples if each.get("threads") is not None), default=None),
            "threads_max": max((each["threads"] for each in samples if each.get("threads") is not None), default=None),
            "cpu_seconds": cpu, "cpu_seconds_per_hour": round(cpu / (seconds / 3600.0), 1) if seconds else None,
            "events_answered": len(answered), "events": len(report.get("events") or []),
            "cpu_seconds_per_event": round(cpu / len(answered), 2) if answered else None,
            "warmup_s": memory.get("warmup_s"), "enough": memory.get("enough"),
            "queue": report.get("queue"), "started_utc": report.get("started_utc")}


# ------------------------------------------------------------------------------------------------------ the markdown


def load_line(loads: list) -> str:
    """One line about the PC's load over the run: the median and the highest CPU percent, the median memory use, and the
    most of each busy program name seen at once."""
    cpu = [each["cpu_percent"] for each in loads if each.get("cpu_percent") is not None]
    mem = [each["memory_percent"] for each in loads if each.get("memory_percent") is not None]
    busiest = {}
    for each in loads:
        for name, count in (each.get("busy") or {}).items():
            busiest[name] = max(busiest.get(name, 0), count)
    parts = ["%d readings" % len(loads)]
    if cpu:
        parts.append("CPU busy median %.0f %%, highest %.0f %%" % (statistics.median(cpu), max(cpu)))
    if mem:
        parts.append("memory in use median %.0f %%" % statistics.median(mem))
    if busiest:
        parts.append("most at once: " + ", ".join("%s %d" % (name, count) for name, count in sorted(busiest.items())))
    return "; ".join(parts)


def row_line(label: str, python: dict, rust: dict, scale: float = 1.0, digits: int = 1) -> str:
    gain = ratio(python.get("median") if python else None, rust.get("median") if rust else None)
    return "| %s | %s | %s | %s |" % (label, cell(python, scale, digits), cell(rust, scale, digits), times(gain))


def soak_lines(soak_found: dict) -> list:
    out = ["| 24 h soak (paired run %s) | v0.6.26 | Rust | |" % (soak_found.get("run") or "-"), "|---|---|---|---|"]
    python, rust = soak_found.get("python") or {}, soak_found.get("rust") or {}

    def pair(label, key, scale=1.0, digits=1, suffix=""):
        a, b = python.get(key), rust.get(key)
        out.append("| %s | %s | %s | |" % (label, "-" if a is None else "%.*f%s" % (digits, a * scale, suffix),
                                         "-" if b is None else "%.*f%s" % (digits, b * scale, suffix)))

    pair("private at the first sample (MiB)", "first_private", 1 / MIB, 2)
    pair("private, reference window median (MiB)", "reference_window_median", 1 / MIB, 2)
    pair("private, last window median (MiB)", "last_window_median", 1 / MIB, 2)
    pair("rise between the windows (MiB)", "rise", 1 / MIB, 2)
    pair("slope after the warm-up (MiB per day)", "slope_bytes_per_day", 1 / MIB, 2)
    pair("handles, max", "handles_max", 1, 0)
    pair("threads, max", "threads_max", 1, 0)
    pair("CPU seconds in 24 h", "cpu_seconds", 1, 0)
    pair("CPU seconds per hour", "cpu_seconds_per_hour", 1, 1)
    pair("CPU seconds per answered event", "cpu_seconds_per_event", 1, 2)
    pair("events answered", "events_answered", 1, 0)
    return out


def bytes_of(entry):
    """The size in bytes of an archives() entry ({"name", "bytes", "sha256"}), of a plain number, or None."""
    return entry.get("bytes") if isinstance(entry, dict) else entry


def sizes_lines(sizes: dict) -> list:
    out = []
    binaries = sizes.get("binaries") or {}
    if binaries:
        out += ["| raw binary (this tree, release) | bytes | MiB | goal |", "|---|---|---|---|"]
        for edition, files in binaries.items():
            for name, size in files.items():
                goal = "at most 6 MiB" if size is not None else ""
                out.append("| %s %s | %s | %s | %s |" % (edition, name, "-" if size is None else "{:,}".format(size),
                                                       common.mib(size), goal))
    archives = sizes.get("archives") or {}
    if archives:
        out += ["", "| the four release files | v0.6.26 | this tree | goal |", "|---|---|---|---|"]
        goals = {"standard zip": "at most 5 MiB", "advanced zip": "at most 6.5 MiB"}
        names = [name for name in ("standard zip", "standard setup", "advanced zip", "advanced setup")
                 if name in (archives.get("v0626") or {}) or name in (archives.get("tree") or {})]
        for name in names:
            old, new = bytes_of((archives.get("v0626") or {}).get(name)), bytes_of((archives.get("tree") or {}).get(name))
            out.append("| %s | %s | %s | %s |" % (name, common.mib(old), common.mib(new), goals.get(name, "")))
    return out


def abort_lines(found: dict) -> list:
    if not found:
        return []
    out = ["| panic = abort, release build in a target of its own | unwind (bytes) | abort (bytes) | saved | deflated saved |",
           "|---|---|---|---|---|"]
    for key, each in sorted(found.get("files", {}).items()):
        if each.get("unwind") is None or each.get("abort") is None:
            out.append("| %s | %s | %s | - | - |" % (key, each.get("unwind"), each.get("abort")))
            continue
        saved = each["unwind"] - each["abort"]
        deflated = each["unwind_deflated"] - each["abort_deflated"]
        out.append("| %s | %s | %s | %s (%.1f %%) | %s |" % (
            key, "{:,}".format(each["unwind"]), "{:,}".format(each["abort"]), "{:,}".format(saved),
            100.0 * saved / each["unwind"], "{:,}".format(deflated)))
    return out


def sheet(found: dict) -> str:
    """The markdown sheet of a `baseline_all` report."""
    summary = rounds_summary(found)
    ticks = tick_summary(found)
    lines = ["# Baselines for stage 4 (RUSTIFY-DESIGN 5), taken by seat r0base", "",
             "Taken %s on `%s` (%s): v0.6.26 FINAL (the tag, bundled Python %s) against this tree's Rust release build." % (
                 found.get("taken_utc", "?"), found.get("commit", "?"), found.get("machine", "this PC"),
                 found.get("python_version", "?")), "",
             "%d interleaved rounds (the engines' order swapped every round); a cell is the median, then the 10th-90th percentile and "
             "the number of samples. Gain is v0.6.26 divided by Rust. Raw numbers: `%s`." % (
                 found.get("rounds", 0), found.get("raw_name", "baseline.json")), "",
             "**PC load (read before and after every measurement)**: " + load_line(found.get("loads") or []), "",
             "A busy PC lengthens every number here, the v0.6.26 and the Rust ones alike (they were taken one beside the other); "
             "for a figure to quote, rerun `python -X utf8 tests/rustdiff/baseline_all.py` on a quiet PC.", "",
             "| measure | v0.6.26 | Rust | gain |", "|---|---|---|---|"]

    def row(label, key, scale=1.0, digits=1):
        both = summary.get(key) or {}
        if both.get("python", {}).get("n") or both.get("rust", {}).get("n"):
            lines.append(row_line(label, both.get("python", {}), both.get("rust", {}), scale, digits))

    row("host start: process to 'watcher started' (s)", "host started", 1, 3)
    row("host start: process to first heartbeat (s)", "host heartbeat", 1, 3)
    if summary.get("core start", {}).get("rust", {}).get("n"):
        lines.append("| core's share: car_start to first snapshot (ms) | - | %s | |" % cell(summary["core start"]["rust"], 1, 1))
        lines.append("| core's share: car_start to the surfaces event (ms) | - | %s | |" % cell(summary["core surfaces"]["rust"], 1, 1))
        lines.append("| bridge `get_status` in-process (ms, p50 of 200 calls per run) | - | %s | |" % cell(summary["core bridge"]["rust"], 1, 3))
    row("`bridge status` round trip (ms)", "cli bridge", 1, 1)
    row("MCP server's first reply (ms)", "cli mcp", 1, 1)
    row("(floor) python boot + refguard only (ms)", "cli boot", 1, 1)
    row("host private memory 10 s after start (MiB)", "start private", 1 / MIB, 2)
    row("host working set 10 s after start (MiB)", "start working_set", 1 / MIB, 2)
    row("host handles 10 s after start", "start handles", 1, 0)
    row("host threads 10 s after start", "start threads", 1, 0)
    row("host private memory after 1 h (MiB)", "hour private", 1 / MIB, 2)
    row("host working set after 1 h (MiB)", "hour working_set", 1 / MIB, 2)
    row("host handles after 1 h", "hour handles", 1, 0)
    row("host threads after 1 h", "hour threads", 1, 0)
    row("host CPU seconds in the first hour", "hour cpu_seconds", 1, 1)
    lines.append("")
    if ticks:
        lines += ["| tick latency (`Engine.tick`, waiting records) | v0.6.26 p50 ms | Rust p50 ms | gain p50 | v0.6.26 p99 ms | Rust p99 ms | gain p99 "
                  "| Rust allocs per tick | Rust bytes per tick |", "|---|---|---|---|---|---|---|---|---|"]
        for each in ticks:
            python, rust = each["python"], each["rust"]
            lines.append("| %d records | %s | %s | %s | %s | %s | %s | %s | %s |" % (
                each["records"], cell(python["p50"], 1, 2), cell(rust["p50"], 1, 3), times(ratio(python["p50"]["median"], rust["p50"]["median"])),
                cell(python["p99"], 1, 2), cell(rust["p99"], 1, 3), times(ratio(python["p99"]["median"], rust["p99"]["median"])),
                "-" if not rust["allocs"]["n"] else "{:,.0f}".format(rust["allocs"]["median"]),
                "-" if not rust["alloc_bytes"]["n"] else "{:,.0f}".format(rust["alloc_bytes"]["median"])))
        lines.append("")
        lines.append("Tick rows are percentiles of one run of each side per round, so the spread is over the rounds' p50 and p99. Samples per "
                     "round, v0.6.26 (a slow size stops after three samples inside the budget): " + "; ".join(
                         "%d records %s" % (each["records"], sorted(set(each["python"]["samples"]))) for each in ticks) + ".")
        lines.append("")
    if found.get("soak"):
        lines += soak_lines(found["soak"]) + [""]
    if found.get("sizes"):
        lines += sizes_lines(found["sizes"]) + [""]
    if found.get("abort"):
        lines += abort_lines(found["abort"]) + [""]
    for note in found.get("notes") or []:
        lines.append("* " + note)
    return "\n".join(lines).rstrip() + "\n"
