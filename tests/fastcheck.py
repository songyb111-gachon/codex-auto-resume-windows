"""The fast check that stands in for the 24-hour run (v0.6.28): one command, one verdict for both editions.

    python -X utf8 tests/fastcheck.py                                  every part, both editions: the table, then PASS or FAIL
    python -X utf8 tests/fastcheck.py --part days --edition advanced   one part alone (--list names them)
    python -X utf8 tests/fastcheck.py --edition advanced --step repeat_engine   one step alone, or beside the parts asked for
    python -X utf8 tests/fastcheck.py --prove                          every fault planted in the real programs too (as many runs more)

The parts, each with what it stands for in the 24-hour run:

    past      each growth a 24-hour run or the app in use ever found, put back one at a time, must be found (repeatcheck/repeatrust.py,
              and the plants of test_repeat_check and test_repeat_window)
    actions   everything the app does again and again, done N, 2N and 4N times: the engine's events, the whole watcher's ticks and
              commands, the tray, the Dashboard and the setup window in Rust (the real ones, each on a desktop of its own; and
              leaks planted in them, which must be found), the C# Dashboard, what shows itself (on a desktop of its own), and
              the list of all that repeats
    days      twenty-four simulated days of the watcher on its own heap: every event answered, no second send, no file left or
              unbounded, what stays held from day 8 to day 24, committed pages at rest every six hours, two days of planted faults
    real      the real host and core together for nineteen minutes, the light drawn: a day's events (rustdiff/soak.py --short)

When only named window actions fail, the report gives their first reading and one more in a fresh process with a different seed.
Nothing is shown, nothing of this PC's installation, Codex or registry is read or written: each part says how in its own file.
One thing runs at a time, below normal priority. A part builds what it needs. The reports and logs go to --keep, or to a new folder inside it
where it holds anything already (default: a temporary folder, kept where something failed).
Not a test module: `python -m unittest` does not run it. CI runs `actions` inside its suites, but for the advanced
engine's events and the Rust surfaces', and those and the rest in rust.yml's `fast-check`, but for the advanced edition's days,
which are a workflow of their own, long-days.yml (tests/test_fastcheck_parts.py holds that together they are the whole of it).
"""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
FLAGS = getattr(subprocess, "CREATE_NO_WINDOW", 0) | getattr(subprocess, "BELOW_NORMAL_PRIORITY_CLASS", 0)
EDITIONS = ("standard", "advanced")
PARTS = ("past", "actions", "days", "real")
WORKSPACE = {"standard": ROOT / "src" / "rust", "advanced": ROOT / "src" / "advanced" / "rust"}
CRATE = {"standard": "car-harness", "advanced": "car-adv"}
FAULTS = ("crash", "queue-fails", "sent-twice", "icons-kept")
GUARDS = ("ENGINE", "POWER", "LAUNCH", "PROCESSES", "SECRETS", "NETWORK")


class Step:
    """One program of a part: what it is, how it is run, and what it must end with (`fails`: a planted fault, which must fail)."""

    def __init__(self, part: str, edition: str, name: str, command: list, folder: Path = ROOT, told: dict | None = None,
                 fails: str | None = None, build: list | None = None, host: list | None = None):
        self.part, self.edition, self.name, self.command = part, edition, name, [str(one) for one in command]
        self.folder, self.told, self.fails, self.build, self.host = folder, told or {}, fails, build, host
        self.seconds, self.passed, self.said = 0.0, False, ""


def modules(part: str, edition: str, name: str, *names: str) -> Step:
    folder = ROOT / "src" / "advanced" / "tests" if edition == "advanced" else ROOT / "tests"
    sys.path.insert(0, str(ROOT / "scripts/build"))
    import ref26
    paths = [ROOT / "tests", *ref26.roots(edition == "advanced")] + ([ROOT / "src/advanced/tests"] if edition == "advanced" else [])
    return Step(part, edition, name, [sys.executable, "-X", "utf8", "-m", "unittest", "-v", *names], folder,
                {"PYTHONPATH": os.pathsep.join(map(str, paths))})


def cargo(part: str, edition: str, test: str, told: dict | None = None, crate: str | None = None) -> Step:
    # Optimized, or a simulated day takes ten times as long: the code judged is the same.
    line = ["cargo", "test", "--locked", "-p", crate or CRATE[edition], "--test", test]
    if test == "repeat_engine":
        # It knows a list with a limit by the function that fills it (repeat/events.rs BOUNDED), and an optimized build may
        # fold that function into its caller: GitHub's did, `corroborated` into `collect` (run 51716818461), this PC's not.
        # Run 52541320435 likewise attributed accepted's bounded turn IDs to latest_failures.
        # `LocalSource::accepted` into `latest_failures` in the advanced edition (run 52435629036).
        for crate in ("car-engine", "car-codex") + (("car-adv",) if edition == "advanced" else ()):
            line += ["--config", "profile.test.package.%s.opt-level=0" % crate]
    return Step(part, edition, test, line + ["--", "--nocapture"], WORKSPACE[edition], {"CARGO_PROFILE_TEST_OPT_LEVEL": "2", **(told or {})},
                build=line + ["--no-run"])


def soak(edition: str, keep: Path, fault: str | None = None) -> Step:
    where = WORKSPACE[edition] / "target" / "soakprobe"
    # The host is the standard workspace's in both editions, as the archives carry it (car-tray), built for the soak.
    host = WORKSPACE["standard"] / "target" / "soakprobe"
    crates = ["-p", "car-host"] if edition == "standard" else ["-p", "car-adv-host", "-p", "car-adv-bin"]
    feature = "car-host/soak-probe" if edition == "standard" else "car-adv-host/soak-probe"
    name = "real-%s%s" % (edition, "-" + fault if fault else "")
    line = [sys.executable, "-X", "utf8", ROOT / "tests" / "rustdiff" / "soak.py", "--short", "--edition", edition,
            "--core-dir", where / "release", "--host-exe", host / "release" / "CodexAutoResume.exe", "--report-dir", keep, "--report-name", name] + (["--fault", fault] if fault else [])
    return Step("real", edition, "soak --short" + (" with " + fault if fault else ""), line, ROOT, fails=fault,
                build=["cargo", "build", "--release", "--locked", *crates, "--features", feature, "--target-dir", str(where)],
                host=["cargo", "build", "--release", "--locked", "-p", "car-tray", "--features", "soak", "--target-dir", str(host)])


def steps(parts, editions, keep: Path, prove: bool, named=()) -> list:
    """The steps of `parts`, and of the other parts those `named`."""
    if named:
        return [step for step in steps(PARTS, editions, keep, prove) if step.part in parts or step.name in named]
    found = []
    for edition in editions:
        standard = edition == "standard"
        if "past" in parts:
            found.append(Step("past", edition, "repeatrust", [sys.executable, "-X", "utf8", ROOT / "tests/repeatcheck/repeatrust.py",
                                                              "--edition", edition]))
            if standard:
                found.append(modules("past", edition, "the window's", "test_repeat_window.PlantTests"))
        if "actions" in parts:
            found += [cargo("actions", edition, "repeat_engine"), cargo("actions", edition, "repeat_host")]
            if standard:
                # The C# host's own (test_repeat_check) stay in the suites until C# is gone; the release has this one.
                found += [cargo("actions", edition, "repeat_tray", crate="car-tray"),
                          Step("actions", edition, "repeatrust-tray", [sys.executable, "-X", "utf8", ROOT / "tests/repeatcheck/repeatrust.py", "--tray"]),
                          cargo("actions", edition, "repeat_dashboard", crate="car-window"),
                          cargo("actions", edition, "repeat_setup", crate="car-installer"),
                          Step("actions", edition, "repeatrust-windows", [sys.executable, "-X", "utf8", ROOT / "tests/repeatcheck/repeatrust.py",
                                                                          "--windows", "--edition", edition]),
                          modules("actions", edition, "the Dashboard", "test_repeat_window.WindowTests", "test_repeat_coverage")]
            else:
                found += [cargo("actions", edition, "repeat_threads"),
                          cargo("actions", edition, "repeat_advanced", crate="car-adv-window"),
                          Step("actions", edition, "repeatrust-windows", [sys.executable, "-X", "utf8", ROOT / "tests/repeatcheck/repeatrust.py",
                                                                          "--windows", "--edition", edition]),
                          modules("actions", edition, "the Dashboard", "test_repeat_advanced")]
        if "days" in parts:
            found.append(cargo("days", edition, "repeat_days"))
        if "real" in parts:
            found += [soak(edition, keep, fault) for fault in (None,) + (FAULTS if prove else ())]
    return found


def environment(told: dict, real: bool = False) -> dict:
    environ = dict(os.environ, CARGO_TERM_COLOR="never", **told)
    for guard in GUARDS:
        # The real programs find the stand-in Codex app soak.py starts by this PC's process list, as the 24-hour run did:
        # with the process guard set they see no app and every recovery waits for one (run 2026-12-21, 8 of 24 answered).
        # soak.py sets the guards it keeps itself (engine, power, launch).
        if real and guard == "PROCESSES":
            continue
        environ.setdefault("CAR_NO_REAL_" + guard, "1")
    # A path where there is no Codex, so none of this PC's is ever found.
    environ.setdefault("CODEX_AUTO_RESUME_CODEX_EXE", str(Path(tempfile.gettempdir()) / "car-no-codex" / "codex.exe"))
    return environ


# program.rs prints one verdict per action, then every unsuccessful child's exit status.
PROGRAMS = {"repeat_tray": "tray", "repeat_setup": "setup", "repeat_dashboard": "repeat_dashboard", "repeat_advanced": "repeat_advanced"}


def readings(text: str) -> dict[str, list[str]]:
    found = {}
    for name, why in re.findall(r"(?m)^[ \t]*WRONG ([\w-]+): (.+)$", text):
        found.setdefault(name, []).append(why)
    return found


def measure_again(step: Step, environ: dict, log: Path, text: str) -> None:
    first = readings(text)
    # Even one other child that crashed, timed out or failed without a reading leaves the whole step red.
    failed = re.findall(r"(?m)^" + PROGRAMS[step.name] + r": failed (.+)$", text)
    if not first or len(failed) != 1:
        return
    try:
        children = json.loads(failed[0])
    except ValueError:
        return
    if not isinstance(children, list) or not all(isinstance(child, str) for child in children):
        return
    if sorted(children) != sorted(name + " Ok(1)" for name in first):
        return
    try:
        seed = int(environ.get("CAR_REPEAT_SEED", "20261226"))
    except ValueError:
        seed = 20261226
    seed = str((seed + 1) % (1 << 64))
    reports = []
    step.passed = True
    for name, reasons in first.items():
        env = dict(environ, CAR_REPEAT_ONLY=name, CAR_REPEAT_SEED=seed)
        with log.open("a+b") as out:
            out.write(("\nSecond measurement of %s (seed %s)\n" % (name, seed)).encode())
            out.flush()
            start = out.tell()
            code = subprocess.run(step.command, cwd=step.folder, env=env, stdout=out, stderr=subprocess.STDOUT, creationflags=FLAGS).returncode
            out.seek(start)
            second = out.read().decode("utf-8", errors="replace").replace("\r\n", "\n")
        wrong = readings(second)
        # program::every also exits successfully when the filter selected nothing.
        measured = re.search(r"(?m)^" + re.escape(name) + r"[ \t]+N=[1-9]\d*\b", second)
        if code == 0 and measured and not wrong and PROGRAMS[step.name] + ": failed []" in second.splitlines():
            result = "passed"
        else:
            step.passed = False
            result = " / ".join(wrong.get(name, [])) or ("ended with %d" % code if code else "no reading")
        reports.append("%s measured twice, first %s, second %s (seed %s)" % (name, " / ".join(reasons), result, seed))
    step.said = " | ".join(reports)
    with log.open("a", encoding="utf-8") as out:
        print("\n" + step.said, file=out)


def run(step: Step, keep: Path) -> None:
    log = keep / ("%s-%s-%s.log" % (step.part, step.edition, "".join(c if c.isalnum() else "-" for c in step.name)))
    environ = environment(step.told, step.part == "real")
    if step.build:
        with open(str(log) + ".build", "w", encoding="utf-8") as out:
            code = subprocess.run(step.build, cwd=step.folder if step.part != "real" else WORKSPACE[step.edition], env=environ, stdout=out,
                                  stderr=subprocess.STDOUT, creationflags=FLAGS).returncode
            if step.host and not code:
                code = subprocess.run(step.host, cwd=WORKSPACE["standard"], env=environ, stdout=out, stderr=subprocess.STDOUT,
                                      creationflags=FLAGS).returncode
        if code:
            step.said = "did not build: " + str(log) + ".build"
            return
    began = time.monotonic()
    with open(log, "w", encoding="utf-8") as out:
        code = subprocess.run(step.command, cwd=step.folder, env=environ, stdout=out, stderr=subprocess.STDOUT, creationflags=FLAGS).returncode
    text = log.read_text(encoding="utf-8", errors="replace")
    step.passed = code == 0
    # Cargo can report its own test failure code. Require the program's normal failure exit in that case.
    verdict = code == 1 or (code == 101 and text.rstrip().endswith("(exit code: 1)"))
    if verdict and step.part == "actions" and step.name in PROGRAMS and not step.fails:
        measure_again(step, environ, log, text)
    step.seconds = time.monotonic() - began
    if step.part == "real":
        step.passed, step.said = real(keep / (step.command[step.command.index("--report-name") + 1] + ".json"), step.fails)
        # The report is written before the run's last lines: soak.py's own word is its code, 1 where a planted fault was found.
        if step.passed and code != (1 if step.fails else 0):
            step.passed, step.said = False, "ended with %d, whatever its report says" % code
    if not step.passed:
        step.said = step.said or next((line.strip() for line in text.splitlines() if "WRONG" in line or "not found" in line
                                       or "kept: " in line or line.startswith("FAIL")), "ended with %d" % code)
        step.said += "  (%s)" % log


def real(report: Path, fault: str | None) -> tuple:
    """Whether a run of the real programs ended as it must, and what it said: passed, or, with a fault, failed by that fault's own words."""
    if not report.is_file():
        return False, "no report"
    verdict = json.loads(report.read_text(encoding="utf-8"))["verdict"]
    said = {"crash": not verdict["no_crash"], "queue-fails": bool(verdict["answers"]["failed"]),
            "sent-twice": bool(verdict["answers"]["duplicate_sends"]), "icons-kept": "gdi rose" in verdict["memory"]["why"]}
    if fault:
        return said[fault], "found" if said[fault] else "not found: " + verdict["memory"]["why"]
    return bool(verdict["passed"]), verdict["memory"]["why"]


def table(done: list, parts, editions) -> str:
    lines = ["", "%-9s %-9s %-32s %-5s %7s" % ("part", "edition", "", "", "seconds")]
    for step in done:
        lines.append("%-9s %-9s %-32s %-5s %7.0f  %s" % (step.part, step.edition, step.name, "ok" if step.passed else "FAIL", step.seconds,
                                                          "" if step.passed and step.part == "real" and not step.fails else step.said))
    for part in parts:
        lines.append("%-9s %s s in all" % (part, round(sum(step.seconds for step in done if step.part == part))))
    missing = [word for word in PARTS if word not in parts] + [word for word in EDITIONS if word not in editions]
    if missing:
        lines.append("not run: %s - this is no verdict on the whole" % ", ".join(missing))
    return "\n".join(lines)


def say(step: Step) -> None:
    print("%-9s %-9s %-32s %-5s %7.0f  %s" % (step.part, step.edition, step.name, "ok" if step.passed else "FAIL", step.seconds, step.said),
          flush=True)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--part", action="append", choices=PARTS)
    parser.add_argument("--step", action="append", default=[], help="one step by its name (--list), whatever its part")
    parser.add_argument("--edition", action="append", choices=EDITIONS)
    parser.add_argument("--prove", action="store_true", help="also run the real programs with each planted fault, which must be found")
    parser.add_argument("--list", action="store_true", help="what would run, and run nothing")
    parser.add_argument("--keep", type=Path, help="a folder outside the repository for the logs and reports")
    options = parser.parse_args(argv)
    if options.keep and ROOT in options.keep.resolve().parents:
        parser.error("--keep is a folder outside the repository")
    parts, editions = options.part or (() if options.step else PARTS), options.edition or EDITIONS
    keep = (options.keep or Path(tempfile.mkdtemp(prefix="car-fastcheck-"))).resolve()
    if not options.list and keep.is_dir() and any(keep.iterdir()):
        # An earlier run's reports are here: read as this one's they would pass a run that never began.
        keep = Path(tempfile.mkdtemp(prefix="run-", dir=keep))
    every = steps(parts, editions, keep, options.prove, options.step)
    unknown = set(options.step) - {step.name for step in every}
    if unknown:
        parser.error("no such step here: %s" % ", ".join(sorted(unknown)))
    if options.list:
        print("\n".join("%-8s %-9s %s" % (step.part, step.edition, " ".join(step.command)) for step in every))
        return 0
    if sys.platform != "win32":
        parser.error("the app is Windows'")
    keep.mkdir(parents=True, exist_ok=True)
    began = time.monotonic()
    for step in every:
        run(step, keep)
        say(step)
    passed = all(step.passed for step in every)
    print(table(every, parts, editions))
    print("%s: %d of %d, %.0f minutes with the builds%s" % ("PASS" if passed else "FAIL", sum(step.passed for step in every), len(every),
                                                          (time.monotonic() - began) / 60, "" if passed else "; logs: %s" % keep))
    if passed and not options.keep:
        shutil.rmtree(keep, ignore_errors=True)
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
