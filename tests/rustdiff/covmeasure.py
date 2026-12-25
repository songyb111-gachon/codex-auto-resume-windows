"""Which Rust code no test or diff runs (seat cov): the compiler's own coverage, nothing downloaded.

    python -X utf8 tests/rustdiff/covmeasure.py all --work D:\\car-target\\cov --report <folder>
    python -X utf8 tests/rustdiff/covmeasure.py build|test|rustdiff|frozen|proxy|report --work W --report R [-k NAME ...]

From the repository root. Python standard library only; the toolchain's llvm-tools-preview component (llvm-profdata,
llvm-cov, found beside the pinned rustc) does the counting.

* `build`: both workspaces with `-C instrument-coverage` (and `-runtime-counter-relocation`, which continuous mode needs;
  continuous mode itself, `%c`, is not used: on Windows it made an instrumented loop over 100 times slower) into `<work>/target/std` and `<work>/target/adv` -
  never a workspace's own target/. Release binaries, libraries and examples (what tests/rustdiff runs) and the test
  binaries (`cargo test --no-run`). The release profile keeps its settings but LTO and the one codegen unit (build time
  only) and strip (llvm-cov reads the binary). Every artifact cargo names is listed in `<work>/objects.txt`.
* `test`: `cargo test --locked --no-fail-fast` in both workspaces on those builds.
* `rustdiff`: tests/rustdiff/run.py (no `--build`: it would build without instrumentation) with CARGO_TARGET_DIR,
  CARGO_TARGET_DIR_ADVANCED, CODEX_AR_ADVSTORE_EXE and CODEX_AR_ADVSERVE_EXE pointing at the instrumented builds;
  `--reference v0.6.26 --reference-python bundled` and the `-k` patterns given.
* `frozen`: the 15 frozen scenario modules (tests/neutral.py) through scripts/test_parts.py's worker on
  CODEX_AR_CORE=rust - car-engine's main exerciser, through engineproxy's `car-harness serve`.
* `proxy`: tests/rustdiff/advproxy/ledger.py --run on the GREEN files named (or all of GREEN).
* `report`: llvm-profdata merge of every stage's profiles, llvm-cov export over every object, and `<report>/summary.json`
  (per crate and file: lines and regions, test modules and test files apart) and `<report>/unreached.json` (every
  product function no run entered, file and line range), plus llvm-cov's HTML in `<report>/html`.

A seat measuring its own files (seat covinst) builds only the crates it touched (`--package std:car-bin --package
adv:car-adv-bin ...`, test binaries of those alone), runs a "before" and an "after" set into profile folders of their
own (`--prof before` / `--prof after`) and reports each set apart (`report --stages before` and `--stages before,after`).

Every run has the guards: CODEX_AUTO_RESUME_CODEX_EXE at a missing path, CAR_NO_REAL_ENGINE, CAR_NO_POWER_ACTION,
CAR_NO_REAL_REGISTRY (private hives under the work folder), CAR_NO_REAL_TOAST (a file there), CAR_NO_REAL_IPC, and the
names LAUNCH, PROCESSES, SECRETS and NETWORK as well (no code reads those today). Each process writes its own profile:
LLVM_PROFILE_FILE = `<work>/prof/<stage>/%p-%m.profraw`. A profile is written when a process exits - through the C
runtime's exit, or std::process::exit through EXIT_SHIM below; one a test kills (TerminateProcess) writes none.
"""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
STD = ROOT / "src" / "rust"
ADV = ROOT / "src" / "advanced" / "rust"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
# CREATE_NO_WINDOW gives a child a console of its own; without handles named, its output would go there, not to ours
STREAMS = {"stdout": sys.stdout, "stderr": sys.stderr}
FLAGS = "-C instrument-coverage -C llvm-args=-runtime-counter-relocation"
GUARDS = ("ENGINE", "LAUNCH", "PROCESSES", "SECRETS", "NETWORK", "IPC")
# The folder under <work> the builds go to (--target): a second build beside a run that still uses the first.
TARGET = ["target"]
# The workspaces `build` and `test` work in (--only: one of them, seat covcases), and what `test` hands cargo test in place of
# `--workspace` (--cargo-test: one crate's test file, say).
WORKSPACES = [("std", "adv")]
CARGO_TEST: list = []
# Profiles merged earlier, merged again with this run's (--with-profdata: a later seat counts its own runs on top of the
# whole measurement - functions whose source did not change keep their hash, so their counts still apply).
EARLIER: list = []
# Seat covinst: the packages a build and a test stage are limited to (--package std:NAME / adv:NAME; none: every member),
# and the profile folder a test or rustdiff stage writes to (--prof; default: the stage's own name), so one instrumented
# build of the crates a seat touched can measure a "before" and an "after" set of runs apart (--stages for the report).
PACKAGES: dict = {"std": [], "adv": []}
PROF: list = []
# std::process::exit is ExitProcess on Windows, which skips the C runtime's atexit list - where the profile runtime writes
# its file - and every product binary ends that way (car-bin, car-harness serve, the stub, car-legacy, car-adv-bin). This
# object, linked into every coverage build (never a product build), defines the import slot `__imp_ExitProcess` (an object
# file's definition is taken before kernel32's import library), writes the profile and then calls the real ExitProcess.
EXIT_SHIM = r"""
#![no_std]
unsafe extern "C" {
    fn __llvm_profile_write_file() -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleA(name: *const u8) -> *mut core::ffi::c_void;
    fn GetProcAddress(module: *mut core::ffi::c_void, name: *const u8) -> *mut core::ffi::c_void;
}
unsafe extern "system" fn exit_with_profile(code: u32) -> ! {
    unsafe {
        __llvm_profile_write_file();
        let real = GetProcAddress(GetModuleHandleA(b"kernel32.dll\0".as_ptr()), b"ExitProcess\0".as_ptr());
        let real: unsafe extern "system" fn(u32) -> ! = core::mem::transmute(real);
        real(code)
    }
}
#[unsafe(no_mangle)]
pub static __imp_ExitProcess: unsafe extern "system" fn(u32) -> ! = exit_with_profile;
"""


def tools() -> Path:
    sysroot = subprocess.run(["rustc", "--print", "sysroot"], cwd=STD, capture_output=True, text=True,
                             encoding="locale", errors="replace", check=True, creationflags=NO_WINDOW).stdout.strip()
    host = re.search(r"host: (\S+)", subprocess.run(["rustc", "-vV"], cwd=STD, capture_output=True, text=True,
                                                     encoding="locale", errors="replace", check=True,
                                                     creationflags=NO_WINDOW).stdout).group(1)
    return Path(sysroot) / "lib" / "rustlib" / host / "bin"


def exit_shim(work: Path) -> Path:
    """The ExitProcess object (EXIT_SHIM), compiled once into <work> with the pinned rustc."""
    obj = work / "exitshim.obj"
    if not obj.is_file():
        source = work / "exitshim.rs"
        source.write_text(EXIT_SHIM, encoding="utf-8")
        subprocess.run(["rustc", "-O", "--emit=obj", "--crate-type=lib", "-C", "panic=abort", str(source), "-o", str(obj)],
                       cwd=STD, check=True, creationflags=NO_WINDOW)
    return obj


def environment(work: Path, stage: str | None) -> dict:
    env = dict(os.environ)
    flags = FLAGS + (" -C link-arg=%s" % (work / "exitshim.obj") if (work / "exitshim.obj").is_file() else "")
    env.update(RUSTFLAGS=flags, CARGO_BUILD_JOBS=env.get("CARGO_BUILD_JOBS", "4"),
               CARGO_PROFILE_RELEASE_LTO="off", CARGO_PROFILE_RELEASE_CODEGEN_UNITS="16",
               CARGO_PROFILE_RELEASE_STRIP="none", CARGO_INCREMENTAL="0")
    env.pop("RUSTC_WRAPPER", None)
    env["CODEX_AUTO_RESUME_CODEX_EXE"] = str(work / "no-codex-here" / "codex.exe")
    env["CAR_NO_POWER_ACTION"] = "1"
    for name in GUARDS:
        env["CAR_NO_REAL_" + name] = "1"
    env["CAR_NO_REAL_REGISTRY"] = str(work / "hives")
    env["CAR_NO_REAL_TOAST"] = str(work / "toasts.txt")
    target = work / TARGET[0]
    env["CARGO_TARGET_DIR"] = str(target / "std")
    env["CARGO_TARGET_DIR_ADVANCED"] = str(target / "adv")
    env["CODEX_AR_ADVSTORE_EXE"] = str(target / "adv" / "release" / "examples" / "advstore.exe")
    env["CODEX_AR_ADVSERVE_EXE"] = str(target / "adv" / "release" / "examples" / "advserve.exe")
    if stage:
        folder = work / "prof" / (PROF[0] if PROF and stage != "build" else stage)
        folder.mkdir(parents=True, exist_ok=True)
        # no %c: continuous mode works on Windows but made an instrumented loop over 100 times slower (1 s -> past 100 s)
        env["LLVM_PROFILE_FILE"] = str(folder / "%p-%m.profraw")
    return env


def cargo(work: Path, workspace: Path, target: str, args: list, stage: str, objects: list | None = None) -> int:
    env = environment(work, stage)
    env["CARGO_TARGET_DIR"] = str(work / TARGET[0] / target)
    argv = ["cargo", *args, "--locked", "--manifest-path", str(workspace / "Cargo.toml")]
    if objects is None:
        print("$", " ".join(argv), flush=True)
        return subprocess.run(argv, cwd=workspace, env=env, creationflags=NO_WINDOW, **STREAMS).returncode
    argv.append("--message-format=json-render-diagnostics")
    print("$", " ".join(argv), flush=True)
    process = subprocess.Popen(argv, cwd=workspace, env=env, stdout=subprocess.PIPE, stderr=sys.stderr,
                               creationflags=NO_WINDOW)
    for line in process.stdout:
        try:
            message = json.loads(line)
        except ValueError:
            continue
        if message.get("reason") != "compiler-artifact":
            continue
        if message.get("executable"):
            objects.append(message["executable"])
        for name in message.get("filenames", []):
            if name.lower().endswith(".dll"):
                objects.append(name)
    return process.wait()


def chosen(target: str) -> list | None:
    """cargo's package arguments for one workspace: `-p NAME` for each named, None for a workspace none of the names are
    in when some are named, the whole workspace when none are."""
    if not any(PACKAGES.values()):
        return ["--workspace"]
    if not PACKAGES[target]:
        return None
    return [each for name in PACKAGES[target] for each in ("-p", name)]


def build(work: Path, release_only: bool = False) -> int:
    exit_shim(work)
    objects: list = []
    rc = 0
    for workspace, target in ((STD, "std"), (ADV, "adv")):
        packages = chosen(target)
        if target not in WORKSPACES[0] or packages is None:
            continue
        # "build": the build scripts and proc macros are instrumented too (RUSTFLAGS reaches host crates), and without
        # a profile path they would write default_*.profraw into the source folders they run in
        # `--lib` only for the whole workspace: a named package with no library (car-adv-bin) fails the build with it,
        # and a named package's library is built anyway as its programs' and tests' dependency
        kinds = ["--lib", "--bins", "--examples"] if packages == ["--workspace"] else ["--bins", "--examples"]
        rc |= cargo(work, workspace, target, ["build", "--release", *packages, *kinds], "build", objects)
        if not release_only:
            rc |= cargo(work, workspace, target, ["test", "--no-run", *(CARGO_TEST or packages)], "build", objects)
    (work / ("objects.txt" if TARGET[0] == "target" else "objects-%s.txt" % TARGET[0])).write_text("\n".join(sorted(set(objects))) + "\n", encoding="utf-8")
    print("objects: %d" % len(set(objects)), flush=True)
    return rc


def test(work: Path) -> int:
    rc = 0
    for workspace, target in ((STD, "std"), (ADV, "adv")):
        packages = chosen(target)
        if target not in WORKSPACES[0] or packages is None:
            continue
        rc |= cargo(work, workspace, target, ["test", *(CARGO_TEST or packages), "--no-fail-fast"], "test") << 1
    return rc


def rustdiff(work: Path, patterns: list) -> int:
    argv = [sys.executable, "-X", "utf8", str(ROOT / "tests" / "rustdiff" / "run.py"), "--reference", "v0.6.26",
            "--reference-python", "bundled", "-v"]
    for pattern in patterns or []:
        argv += ["-k", pattern]
    print("$", " ".join(argv), flush=True)
    return subprocess.run(argv, cwd=ROOT, env=environment(work, "rustdiff"), creationflags=NO_WINDOW, **STREAMS).returncode


def frozen(work: Path) -> int:
    """The 15 frozen scenario modules (tests/neutral.py MODULES) on the Rust core: scripts/test_parts.py's worker with
    CODEX_AR_CORE=rust, whose Engine is engineproxy's car-engine in `car-harness serve` - the engine's main exerciser."""
    sys.path.insert(0, str(ROOT / "tests"))
    import neutral
    env = environment(work, "frozen")
    env.update(CODEX_AR_CORE="rust", PYTHONPATH="src")
    env.pop("CODEX_AR_EDITION", None)
    argv = [sys.executable, "-X", "utf8", str(ROOT / "scripts" / "test_parts.py"), "--worker", "tests", "--report",
            str(work / "frozen-report.json"), *[name + ".py" for name in neutral.MODULES]]
    print("$", " ".join(argv), flush=True)
    return subprocess.run(argv, cwd=ROOT, env=env, creationflags=NO_WINDOW, **STREAMS).returncode


def proxy(work: Path, files: list) -> int:
    argv = [sys.executable, "-X", "utf8", str(ROOT / "tests" / "rustdiff" / "advproxy" / "ledger.py"), "--run", *files]
    print("$", " ".join(argv), flush=True)
    return subprocess.run(argv, cwd=ROOT, env=environment(work, "proxy"), creationflags=NO_WINDOW, **STREAMS).returncode


# ------------------------------------------------------------------------------------------------------------- report

def kind_of(relative: str) -> tuple[str, str]:
    """(crate, part) of a repository-relative source path: part is product, test (tests/, benches/), example, or
    harness (car-harness, the diffs' own program); crate '' for a file outside the two workspaces."""
    parts = relative.removeprefix("src/").split("/")
    if parts[:2] == ["rust", "crates"] and len(parts) > 3:
        crate, rest = parts[2], parts[3:]
    elif parts[:3] == ["advanced", "rust", "crates"] and len(parts) > 4:
        crate, rest = parts[3], parts[4:]
    else:
        return "", "other"
    if crate == "car-harness":
        return crate, "harness"
    if rest[0] == "build.rs":
        return crate, "build"
    if rest[0] in ("tests", "benches"):
        return crate, "test"
    if rest[0] == "examples":
        return crate, "example"
    return crate, "product"


def test_start(path: Path) -> int:
    """The first line of a `#[cfg(test)]` item of a source file (its test module), or a huge number."""
    try:
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError:
        return 1 << 30
    for number, line in enumerate(lines, 1):
        if line.strip().startswith("#[cfg(test)]"):
            following = " ".join(text.strip() for text in lines[number:number + 3])
            if re.match(r"(pub(\([^)]*\))? )?mod \w+", following):
                return number
    return 1 << 30


def lines_of(segments: list, limit: int) -> tuple[int, int, list]:
    """llvm-cov's line rule on a file's segments, lines before `limit` only: (executable, covered, the uncovered
    line numbers)."""
    by_line: dict = {}
    for segment in segments:
        by_line.setdefault(segment[0], []).append(segment)
    last = max(by_line) if by_line else 0
    wrapped = None
    executable = covered = 0
    missed = []
    for line in range(1, last + 1):
        here = by_line.get(line, [])
        starts = [s for s in here if s[3] and s[4] and not s[5]]
        mapped = bool(starts) or bool(wrapped and wrapped[3] and not wrapped[5])
        if not mapped and wrapped and wrapped[3] and wrapped[5]:
            mapped = bool(here) and any(s[3] for s in here)
        count = 0
        if wrapped and wrapped[3]:
            count = wrapped[2]
        for s in starts:
            count = max(count, s[2])
        if mapped and line < limit:
            executable += 1
            if count > 0:
                covered += 1
            else:
                missed.append(line)
        if here:
            wrapped = here[-1]
    return executable, covered, missed


def fn_name(lines: list, start: int) -> str:
    for number in range(start - 1, max(start - 4, -1), -1):
        if 0 <= number < len(lines):
            found = re.search(r"\bfn\s+(\w+)", lines[number])
            if found:
                return found.group(1)
    for number in range(start - 1, max(start - 400, -1), -1):
        if 0 <= number < len(lines):
            found = re.search(r"\bfn\s+(\w+)", lines[number])
            if found:
                return "closure in " + found.group(1)
    return "?"


def report(work: Path, out: Path, stages: list | None = None) -> int:
    bin_dir = tools()
    out.mkdir(parents=True, exist_ok=True)
    raws = sorted(str(path) for stage in (stages or ("test", "rustdiff", "frozen", "proxy"))
                  for path in (work / "prof" / stage).glob("*.profraw") if path.stat().st_size > 0) + [
        str(Path(each).resolve()) for each in EARLIER]
    listing = out / "profraws.txt"
    listing.write_text("\n".join(raws) + "\n", encoding="utf-8")
    data = out / "merged.profdata"
    subprocess.run([str(bin_dir / "llvm-profdata.exe"), "merge", "-sparse", "-failure-mode=warn", "-f", str(listing), "-o",
                    str(data)], check=True, creationflags=NO_WINDOW)
    objects = sorted({line for listing in sorted(work.glob("objects*.txt"))
                      for line in listing.read_text(encoding="utf-8").splitlines() if line and Path(line).is_file()})
    # a response file: hundreds of objects pass the 32,767 characters of a command line
    response = out / "objects.rsp"
    parts = [objects[0]] + [each for obj in objects[1:] for each in ("-object", obj)]
    response.write_text("".join('"%s"\n' % part.replace("\\", "/") for part in parts), encoding="utf-8")
    args = ["-instr-profile", str(data), "@" + str(response)]
    ignore = ["-ignore-filename-regex", r"(\\|/)(\.cargo|\.rustup|rustc)(\\|/)|^/rustc/"]
    exported = out / "export.json"
    with exported.open("wb") as handle:
        subprocess.run([str(bin_dir / "llvm-cov.exe"), "export", "-format=text", *ignore, *args], stdout=handle, check=True,
                       creationflags=NO_WINDOW)
    subprocess.run([str(bin_dir / "llvm-cov.exe"), "show", "-format=html", "-output-dir", str(out / "html"), *ignore, *args],
                   check=False, creationflags=NO_WINDOW)
    whole = json.loads(exported.read_text(encoding="utf-8"))["data"][0]
    root = str(ROOT).replace("\\", "/").lower() + "/"

    def relative(name: str) -> str | None:
        flat = name.replace("\\", "/")
        return flat[len(root):] if flat.lower().startswith(root) else None

    files = {}
    for entry in whole["files"]:
        rel = relative(entry["filename"])
        if rel is None:
            continue
        crate, part = kind_of(rel)
        limit = test_start(ROOT / rel) if part == "product" else 1 << 30
        executable, covered, missed = lines_of(entry["segments"], limit)
        files[rel] = {"crate": crate, "part": part, "test_from": limit if limit < 1 << 30 else None,
                      "lines": [covered, executable], "llvm_lines": [entry["summary"]["lines"]["covered"],
                                                                     entry["summary"]["lines"]["count"]],
                      "missed_lines": missed, "regions": {}}
    # regions and functions, instantiations merged: a region or a function is reached when any record of it is
    functions: dict = {}
    for record in whole["functions"]:
        names = record["filenames"]
        for region in record["regions"]:
            ls, cs, le, ce, count, file_id, _expanded, kind = region[:8]
            if kind != 0:
                continue
            rel = relative(names[file_id])
            if rel not in files:
                continue
            key = (ls, cs, le, ce)
            files[rel]["regions"][key] = files[rel]["regions"].get(key, False) or count > 0
        body = [r for r in record["regions"] if r[7] == 0 and r[5] == 0]
        rel = relative(names[0]) if names else None
        if rel not in files or not body:
            continue
        start = min(r[0] for r in body)
        end = max(r[2] for r in body)
        key = (rel, start)
        held = functions.setdefault(key, {"file": rel, "start": start, "end": end, "count": 0, "mangled": record["name"]})
        held["count"] += record["count"]
        held["end"] = max(held["end"], end)
    summary: dict = {}
    for rel, entry in sorted(files.items()):
        limit = entry["test_from"] or 1 << 30
        reached = [value for key, value in entry["regions"].items() if key[0] < limit]
        entry["regions"] = [sum(reached), len(reached)]
        crate = summary.setdefault(entry["crate"] or "(other)", {})
        crate[rel] = {key: entry[key] for key in ("part", "lines", "regions", "llvm_lines", "test_from")}
    unreached = []
    cache: dict = {}
    for (rel, start), held in sorted(functions.items()):
        entry = files[rel]
        if held["count"] or entry["part"] != "product" or (entry["test_from"] and start >= entry["test_from"]):
            continue
        lines = cache.setdefault(rel, (ROOT / rel).read_text(encoding="utf-8", errors="replace").splitlines())
        unreached.append({"file": rel, "crate": entry["crate"], "start": start, "end": held["end"],
                          "name": fn_name(lines, start), "lines": held["end"] - start + 1})
    # a closure inside a function that is itself unreached says nothing more
    kept = []
    for item in unreached:
        inside = any(other is not item and other["file"] == item["file"] and other["start"] < item["start"]
                     and other["end"] >= item["end"] for other in unreached)
        if not inside:
            kept.append(item)
    (out / "summary.json").write_text(json.dumps(summary, indent=1), encoding="utf-8")
    (out / "unreached.json").write_text(json.dumps(kept, indent=1), encoding="utf-8")
    (out / "missed_lines.json").write_text(json.dumps({rel: entry["missed_lines"] for rel, entry in files.items()
                                                       if entry["part"] == "product"}), encoding="utf-8")
    totals: dict = {}
    for crate, entries in summary.items():
        for entry in entries.values():
            row = totals.setdefault((crate, entry["part"]), [0, 0, 0, 0])
            row[0] += entry["lines"][0]
            row[1] += entry["lines"][1]
            row[2] += entry["regions"][0]
            row[3] += entry["regions"][1]
    for (crate, part), row in sorted(totals.items()):
        print("%-16s %-8s lines %6d/%-6d %5.1f%%  regions %6d/%-6d %5.1f%%" % (
            crate, part, row[0], row[1], 100.0 * row[0] / max(row[1], 1), row[2], row[3], 100.0 * row[2] / max(row[3], 1)))
    print("profiles %d, objects %d, unreached product functions %d" % (len(raws), len(objects), len(kept)))
    return 0


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(prog="tests/rustdiff/covmeasure.py", description=__doc__.split("\n\n")[0])
    parser.add_argument("stage", choices=["build", "test", "rustdiff", "frozen", "proxy", "report", "all"])
    parser.add_argument("--work", required=True, help="the build and profile folder (outside the repository; on D:)")
    parser.add_argument("--report", help="where the report goes (default: <work>/report)")
    parser.add_argument("--target", default="target", help="the build folder under <work> (default: target)")
    parser.add_argument("--release-only", action="store_true", help="build: the release artifacts only, no test binaries")
    parser.add_argument("-k", dest="patterns", action="append", help="rustdiff: only these test names (run.py's -k)")
    parser.add_argument("--only", choices=["std", "adv"], help="build, test: this workspace alone")
    parser.add_argument("--cargo-test", help="build, test: what cargo test (--no-run) is handed in place of --workspace")
    parser.add_argument("--with-profdata", action="append", default=[], help="report: an earlier merged.profdata to add")
    parser.add_argument("--package", dest="packages", action="append", metavar="std:NAME|adv:NAME",
                        help="build, test: only this package of that workspace (repeatable; none: every member)")
    parser.add_argument("--prof", help="test, rustdiff: the profile folder under <work>/prof (default: the stage's name)")
    parser.add_argument("--stages", help="report: the profile folders merged, comma-separated (default: "
                                         "test,rustdiff,frozen,proxy)")
    parser.add_argument("files", nargs="*", help="proxy: the GREEN files to run (none: every GREEN and ready file)")
    args = parser.parse_args(argv)
    for each in args.packages or []:
        where, _, name = each.partition(":")
        if where not in PACKAGES or not name:
            parser.error("--package wants std:NAME or adv:NAME, not %r" % each)
        PACKAGES[where].append(name)
    if args.prof:
        PROF.append(args.prof)
    work = Path(args.work).resolve()
    work.mkdir(parents=True, exist_ok=True)
    TARGET[0] = args.target
    if args.only:
        WORKSPACES[0] = (args.only,)
    CARGO_TEST[:] = args.cargo_test.split() if args.cargo_test else []
    EARLIER[:] = args.with_profdata
    out = Path(args.report).resolve() if args.report else work / "report"
    rc = 0
    if args.stage in ("build", "all"):
        rc |= build(work, args.release_only)
    if args.stage in ("test", "all"):
        rc |= test(work)
    if args.stage in ("rustdiff", "all"):
        rc |= rustdiff(work, args.patterns) << 2
    if args.stage in ("frozen", "all"):
        rc |= frozen(work) << 3
    if args.stage == "proxy":
        rc |= proxy(work, args.files) << 5
    if args.stage in ("report", "all"):
        rc |= report(work, out, args.stages.split(",") if args.stages else None) << 4
    return rc


if __name__ == "__main__":
    sys.exit(main())
