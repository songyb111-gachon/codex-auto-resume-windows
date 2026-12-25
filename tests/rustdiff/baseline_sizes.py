"""Archive and binary sizes (RUSTIFY-DESIGN 5, rows 7-8; seat R0): the raw bytes of `car_core.dll` and `codex-auto-resume.exe`
per edition, and the four files a release makes (the standard and advanced zip and each one's one-file Setup exe), for the
v0.6.27 alpha and, built OFFLINE from its tag, for v0.6.26.

    python -X utf8 tests/rustdiff/baseline_sizes.py binaries
    python -X utf8 tests/rustdiff/baseline_sizes.py archives --dist DIR [--label alpha]
    python -X utf8 tests/rustdiff/baseline_sizes.py build-tag --tag v0.6.26 --out DIR [--edition standard|advanced|both]
    python -X utf8 tests/rustdiff/baseline_sizes.py build-alpha --out DIR [--build]
    python -X utf8 tests/rustdiff/baseline_sizes.py report --v0626 DIR --alpha DIR [--json FILE]

* `binaries` reads `src/rust/target/release` and `src/advanced/rust/target/release` (or `--standard-dir` / `--advanced-dir`): the
  sizes of the files as the linker wrote them, never a compressed size.
* `archives` finds in `--dist` the two zips and the two Setup exes by their names (Advanced or not, .zip or .exe) and reads
  their sizes and sidecar digests; a missing one is said, not guessed.
* `build-tag` makes v0.6.26's own release files without the network, the way the tag's own workflow made them: the tag's
  tree is taken out of git into a scratch folder (`git archive`, as tests/released.py does), the runtime zip is the one
  already in a build/cache of this repository (`refpython.bundled_zip`, its sha256 checked; never downloaded - the
  build's proxy is a dead local address, so an attempt fails at once), the tag's own `make_gui.ps1` compiles its windows
  and `make_release.py` packs and compiles the Setup. It then says how the standard and advanced zips stand to the
  published pins of this tree's scripts/release.json and, with `--compare-dist DIR`, how many bytes they differ from the
  files of a published (or candidate) folder. A local build is not the published bytes - the windows are C# compiled by this
  PC's csc, and two builds of the in-box compiler can emit other IL - and the size says how far apart they are (measured
  2026-12-01: v0.6.26's standard zip built here is 12,871,298 bytes, the candidate's 12,870,080).
* `build-alpha` is the workflow's sequence for this tree: `make_gui.ps1` for both editions and `rust_release.py` for each
  with `--setup` (`--build` also builds both Rust workspaces first, the way the release run does), into `--out`.
* `report` is the sheet: v0.6.26 -> alpha for each file, and the goals (standard zip at most 5 MiB, advanced at most 6.5
  MiB, each binary at most 6 MiB raw).

Nothing here installs, publishes or touches the real install; a build writes into scratch and `--out` only.
"""
from __future__ import annotations

import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import baseline_common as common  # noqa: E402

ROOT = common.ROOT
EDITIONS = ("standard", "advanced")
# The two files per edition a release makes besides their .sha256 sidecars, and the two a binary list reads.
BINARIES = ("car_core.dll", "codex-auto-resume.exe")
# RUSTIFY-DESIGN 5: the goals after stage 3, in bytes.
GOALS = {"standard zip": 5 * common.MIB, "advanced zip": int(6.5 * common.MIB),
         "car_core.dll": 6 * common.MIB, "codex-auto-resume.exe": 6 * common.MIB}
DEAD_PROXY = "http://127.0.0.1:9"


def file_size(path: Path) -> int | None:
    try:
        return path.stat().st_size if path.is_file() else None
    except OSError:
        return None


def binaries(standard_dir: Path, advanced_dir: Path) -> dict:
    """{edition: {name: raw bytes or None}}."""
    return {"standard": {name: file_size(Path(standard_dir) / name) for name in BINARIES},
            "advanced": {name: file_size(Path(advanced_dir) / name) for name in BINARIES}}


def classify(name: str) -> str | None:
    """Which of the four files `name` is: 'standard zip', 'advanced zip', 'standard setup', 'advanced setup'."""
    lowered = name.lower()
    edition = "advanced" if "advanced" in lowered else "standard"
    if lowered.endswith(".zip"):
        return edition + " zip"
    if lowered.endswith(".exe") and "setup" in lowered:
        return edition + " setup"
    return None


def archives(dist: Path) -> dict:
    """{"standard zip": {"name", "bytes", "sha256"}, ...} for what `dist` holds; an absent file is None."""
    found = {key: None for key in ("standard zip", "standard setup", "advanced zip", "advanced setup")}
    for path in sorted(Path(dist).iterdir()) if Path(dist).is_dir() else []:
        key = classify(path.name)
        if key is None or not path.is_file():
            continue
        sidecar = path.with_name(path.name + ".sha256")
        recorded = sidecar.read_text(encoding="utf-8").split()[0] if sidecar.is_file() else None
        found[key] = {"name": path.name, "bytes": path.stat().st_size, "sha256": recorded}
    return found


def digest(path: Path) -> str:
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def pinned(version: str) -> dict:
    """The published archives' pinned digests for `version`, from this tree's scripts/release.json (the update check's own
    table): {"standard zip": sha256, "advanced zip": sha256}, for the editions that list it."""
    table = json.loads((ROOT / "scripts" / "release.json").read_text(encoding="utf-8"))
    found = {"standard zip": table.get("sha256", {}).get(version),
             "advanced zip": table.get("advanced", {}).get("sha256", {}).get(version)}
    return {key: value for key, value in found.items() if value}


def comparison(built: dict, published: dict, pins: dict) -> list:
    """Lines saying how the files just built stand to the published ones: the size difference and, for each archive, whether
    its digest is the pinned one. A local build is not expected to be the published bytes (the windows are C# compiled by
    this PC's csc, and two builds of the in-box compiler can emit other IL: make_gui.ps1's own comment); the size says how
    far apart they are."""
    lines = []
    for key, each in built.items():
        if not each:
            continue
        other = published.get(key)
        delta = "" if not other else ", %+d bytes against the published file" % (each["bytes"] - other["bytes"])
        pin = pins.get(key)
        verdict = "" if pin is None else ("; its digest IS the pinned one" if digest_of(each) == pin
                                          else "; its digest is not the pinned one (a local build)")
        lines.append("%s: %d bytes%s%s" % (key, each["bytes"], delta, verdict))
    return lines


def digest_of(found: dict) -> str | None:
    return found.get("sha256")


# ------------------------------------------------------------------------------------------------ the tag, offline
def extract_tag(tag: str, folder: Path) -> None:
    """The tag's whole tree out of git into `folder` (never a checkout: no worktree, no branch, no ref changes)."""
    done = subprocess.run(["git", "-C", str(ROOT), "archive", "--format=tar", tag], capture_output=True,
                          creationflags=common.NO_WINDOW)
    if done.returncode != 0:
        raise SystemExit("%s is not in this checkout (git archive: %s)" % (tag, done.stderr.decode("utf-8", "replace")))
    with tarfile.open(fileobj=io.BytesIO(done.stdout)) as tar:
        tar.extractall(folder, filter="data")


def offline_environment() -> dict:
    """The build's environment: a proxy that nothing listens on, so a download is refused at once, not made."""
    environment = {name: value for name, value in os.environ.items() if name.upper() not in ("NO_PROXY",)}
    for name in ("HTTP_PROXY", "HTTPS_PROXY", "http_proxy", "https_proxy", "ALL_PROXY"):
        environment[name] = DEAD_PROXY
    environment["PYTHONDONTWRITEBYTECODE"] = "1"
    return environment


def stage_runtime(tree: Path) -> Path:
    """The cached runtime zip, checked, into the tag tree's own build/cache - where its make_release looks, so its
    `fetch_runtime` finds the file whole and downloads nothing."""
    from rustdiff import refpython
    zipfile_ = refpython.bundled_zip()
    target = tree / "build" / "cache" / zipfile_.name
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(zipfile_, target)
    return target


def run(argv: list, cwd: Path, environment: dict, timeout: float = 3600) -> None:
    done = subprocess.run(argv, cwd=str(cwd), env=environment, capture_output=True, creationflags=common.NO_WINDOW,
                          stdin=subprocess.DEVNULL, timeout=timeout)
    if done.returncode != 0:
        raise SystemExit("%s failed (%d):\n%s\n%s" % (" ".join(map(str, argv[:4])), done.returncode,
                                                      done.stdout.decode("utf-8", "replace")[-2000:],
                                                      done.stderr.decode("utf-8", "replace")[-2000:]))


def build_tag(tag: str, out: Path, editions=EDITIONS, work: Path | None = None) -> list:
    """The tag's own release files for `editions` in `out`; the paths written."""
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    tree = Path(tempfile.mkdtemp(prefix="car-baseline-tag-", dir=work))
    try:
        extract_tag(tag, tree)
        stage_runtime(tree)
        # A tag from before the folders moved keeps its tools in build/.
        tools = next(folder for folder in (tree / "scripts" / "build", tree / "build") if (folder / "make_release.py").is_file())
        environment = offline_environment()
        powershell = shutil.which("powershell") or "powershell"
        for edition in editions:
            arguments = [powershell, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(tools / "make_gui.ps1")]
            run(arguments + (["-Edition", "advanced"] if edition == "advanced" else []), tree, environment)
        for edition in editions:
            run([sys.executable, str(tools / "make_release.py"), "--edition", edition, "--output", str(out)],
                tree, environment)
    finally:
        shutil.rmtree(tree, ignore_errors=True)
    return sorted(out.iterdir())


def build_alpha(out: Path, build: bool = False) -> None:
    """This tree's release files, by the release workflow's own sequence."""
    environment = dict(os.environ, CARGO_BUILD_JOBS=os.environ.get("CARGO_BUILD_JOBS", "2"))
    powershell = shutil.which("powershell") or "powershell"
    for edition in EDITIONS:
        run([powershell, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(ROOT / "scripts" / "build" / "make_gui.ps1")]
            + (["-Edition", "advanced"] if edition == "advanced" else []), ROOT, environment)
    for edition in EDITIONS:
        run([sys.executable, str(ROOT / "scripts" / "build" / "rust_release.py"), "--edition", edition, "--output", str(out),
             "--setup"] + (["--build"] if build else []), ROOT, environment)


# ----------------------------------------------------------------------------------------------------- the sheet
def sheet(v0626: dict, alpha: dict, binary_sizes: dict) -> str:
    """The four files and the binaries as a table: v0.6.26, the alpha, the goal."""
    rows = []
    for key in ("standard zip", "standard setup", "advanced zip", "advanced setup"):
        before, after = v0626.get(key), alpha.get(key)
        rows.append([key, common.mib(before and before["bytes"]), common.mib(after and after["bytes"]),
                     common.mib(GOALS.get(key)) if key in GOALS else "-"])
    for edition in EDITIONS:
        for name in BINARIES:
            size = binary_sizes.get(edition, {}).get(name)
            rows.append(["%s %s (raw)" % (edition, name), "-", common.mib(size), common.mib(GOALS[name])])
    return common.table("sizes: v0.6.26 -> alpha (the goal is a stage-3 goal, not a gate)",
                        ["file", "v0.6.26", "alpha", "goal at most"], rows)


def over_goal(alpha: dict, binary_sizes: dict) -> list:
    """The goals the alpha's numbers miss, as sentences (a report, never a verdict)."""
    missed = []
    for key in ("standard zip", "advanced zip"):
        found = alpha.get(key)
        if found and found["bytes"] > GOALS[key]:
            missed.append("%s %s is over %s" % (key, common.mib(found["bytes"]), common.mib(GOALS[key])))
    for edition in EDITIONS:
        for name in BINARIES:
            size = binary_sizes.get(edition, {}).get(name)
            if size is not None and size > GOALS[name]:
                missed.append("%s %s %s is over %s" % (edition, name, common.mib(size), common.mib(GOALS[name])))
    return missed


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    each = sub.add_parser("binaries")
    each.add_argument("--standard-dir", default=str(ROOT / "src" / "rust" / "target" / "release"))
    each.add_argument("--advanced-dir", default=str(ROOT / "src" / "advanced" / "rust" / "target" / "release"))
    each = sub.add_parser("archives")
    each.add_argument("--dist", required=True)
    each.add_argument("--label", default="")
    each = sub.add_parser("build-tag")
    each.add_argument("--tag", default=common.REFERENCE)
    each.add_argument("--out", required=True)
    each.add_argument("--edition", choices=("standard", "advanced", "both"), default="both")
    each.add_argument("--compare-dist", default=None)
    each = sub.add_parser("build-alpha")
    each.add_argument("--out", required=True)
    each.add_argument("--build", action="store_true")
    each = sub.add_parser("report")
    each.add_argument("--v0626", required=True)
    each.add_argument("--alpha", required=True)
    each.add_argument("--standard-dir", default=str(ROOT / "src" / "rust" / "target" / "release"))
    each.add_argument("--advanced-dir", default=str(ROOT / "src" / "advanced" / "rust" / "target" / "release"))
    each.add_argument("--json", default=None)
    args = parser.parse_args(argv)
    if args.command == "binaries":
        found = binaries(Path(args.standard_dir), Path(args.advanced_dir))
        print(common.table("binaries (raw bytes as linked)", ["edition", "file", "bytes", "size"],
                           [[edition, name, "-" if size is None else size, common.mib(size)]
                            for edition, each_ in found.items() for name, size in each_.items()]))
        return 0
    if args.command == "archives":
        found = archives(Path(args.dist))
        print(common.table("release files in %s %s" % (args.dist, args.label),
                           ["file", "name", "bytes", "size", "sha256"],
                           [[key, "-" if not each_ else each_["name"], "-" if not each_ else each_["bytes"],
                             common.mib(each_ and each_["bytes"]), "-" if not each_ or not each_["sha256"] else each_["sha256"][:16]]
                            for key, each_ in found.items()]))
        return 1 if any(each_ is None for each_ in found.values()) else 0
    if args.command == "build-tag":
        editions = EDITIONS if args.edition == "both" else (args.edition,)
        written = build_tag(args.tag, Path(args.out), editions)
        for path in written:
            print("%s  %s bytes  %s" % (path.name, path.stat().st_size, digest(path)[:16] if path.suffix != ".sha256" else ""))
        built = archives(Path(args.out))
        published = archives(Path(args.compare_dist)) if args.compare_dist else {}
        version = args.tag.lstrip("v")
        for line in comparison(built, published, pinned(version)):
            print(line)
        return 0
    if args.command == "build-alpha":
        build_alpha(Path(args.out), args.build)
        return 0
    before, after = archives(Path(args.v0626)), archives(Path(args.alpha))
    sizes = binaries(Path(args.standard_dir), Path(args.advanced_dir))
    print(sheet(before, after, sizes))
    for line in over_goal(after, sizes):
        print("goal missed: " + line)
    if args.json:
        common.write_report(args.json, {"v0.6.26": before, "alpha": after, "binaries": sizes})
    return 0


if __name__ == "__main__":
    sys.exit(main())
