#!/usr/bin/env python3
"""The standard workspace's `cargo test`, in two parts that run beside each other (rust.yml's `rust` and `rust-tests`).

    python tests/rustdiff/cargo_parts.py --part 1    what is not in part 2: every library, program, example and doc test,
                                                     every other test target, and car-host as it is tested
    python tests/rustdiff/cargo_parts.py --part 2    the test targets of car-harness, and BESIDE
    python tests/rustdiff/cargo_parts.py --list      the test targets of each part

One `cargo test` of the workspace took 48 of the 52 minutes of its job (run 52759810459): 43 of them its 335 test programs, one
after another, 20 car-harness's, 10 of those `repeat_engine` alone.

The cut is by the target's name and never by the crate. The crates switch on each other's test features (car-harness builds
car-codex, car-engine, car-platform and car-store with `soak-probe`), so `-p` or one more `--exclude` would leave out, without
a word, the tests those features hold. Both parts select the whole workspace, as the one run did, and name targets in it: cargo
builds each with the features and the dependencies it had there.

Part 1 is what part 2 is not, so a new crate or target is run without being named here. Before it runs anything a part holds the
list read from the manifests against cargo's own, and refuses where the two differ."""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[2]
WORKSPACE = ROOT / "src" / "rust"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
# Tested by itself, with the four release-only checks left to the package job (rust.yml).
HOST = "car-host"
HOST_LEAVES = ("the_release_dll_has_no_panic_wire", "the_release_dll_has_no_soak_probe")
# Part 2: every test target of this crate, 19.5 minutes of run 52759810459, and two of car-codex's: 149 and 109 seconds.
CRATE = "car-harness"
BESIDE = ("fixr5_helper", "nu11_route")


def targets(workspace: Path = WORKSPACE) -> dict:
    """{crate: its test targets that a plain `cargo test` runs}, from the manifests and the folders as cargo reads them:
    each tests/x.rs and tests/x/main.rs, and what a [[test]] says of one (`test = false` leaves it out)."""
    found = {}
    for manifest in sorted((workspace / "crates").glob("*/Cargo.toml")):
        told = tomllib.loads(manifest.read_text(encoding="utf-8"))
        folder = manifest.parent / "tests"
        names = {path.stem for path in folder.glob("*.rs")} | {path.parent.name for path in folder.glob("*/main.rs")}
        for test in told.get("test", ()):
            if "path" in test:                  # the file it claims is this target, whatever the file is called
                path = Path(test["path"])
                names.discard(path.parent.name if path.name == "main.rs" else path.stem)
            names.add(test["name"])
            if test.get("test") is False:
                names.discard(test["name"])
        found[told["package"]["name"]] = sorted(names)
    return found


def deal(found: dict) -> dict:
    """{1: names, 2: names}. A name two crates have goes with all of them: cargo takes `--test` for every crate."""
    second = {*found.get(CRATE, ()), *BESIDE}
    names = {name for crate, own in found.items() if crate != HOST for name in own}
    return {1: sorted(names - second), 2: sorted(names & second)}


def commands(part: int, found: dict) -> list:
    """The cargo runs of a part. `--test` with a name no crate has is cargo's own error, so a part never shrinks unseen."""
    every = ["--locked", "--workspace", "--exclude", HOST]
    whole = ["cargo", "test", "--no-fail-fast"] + every
    tests = [word for name in deal(found)[part] for word in ("--test", name)]
    if part == 2:
        return [whole + tests]
    skips = [word for name in HOST_LEAVES for word in ("--skip", name)]
    # A plain `cargo test` also builds the examples, and car-ui's render_jobs starts one. `--examples` of `cargo test` would
    # build them as test programs instead.
    return [["cargo", "build"] + every + ["--examples"], whole + ["--lib", "--bins"] + tests, whole + ["--doc"],
            ["cargo", "test", "--locked", "--no-fail-fast", "-p", HOST, "--"] + skips]


def cargo_targets(workspace: Path = WORKSPACE) -> dict:
    """The same as `targets`, as cargo itself answers."""
    said = subprocess.run(["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=workspace, check=True,
                          stdout=subprocess.PIPE, creationflags=NO_WINDOW).stdout
    return {package["name"]: sorted(target["name"] for target in package["targets"] if target["kind"] == ["test"] and target["test"])
            for package in json.loads(said)["packages"]}


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    which = parser.add_mutually_exclusive_group(required=True)
    which.add_argument("--part", type=int, choices=(1, 2))
    which.add_argument("--list", action="store_true")
    args = parser.parse_args(argv)
    found = targets()
    if args.list:
        for part, names in deal(found).items():
            print("part %d: %s" % (part, " ".join(names)))
        return 0
    cargo = cargo_targets()
    if cargo != found:
        differ = sorted(crate for crate in {*cargo, *found} if cargo.get(crate) != found.get(crate))
        print("cargo's test targets are not those this program reads: %s" % ", ".join(differ), file=sys.stderr)
        return 2
    failed = 0
    for command in commands(args.part, found):
        # Each runs whatever the one before it did: a run names all that is wrong. The streams by name: a child started with
        # no console window does not get this one's otherwise.
        print("+ " + " ".join(command[:8]) + " ...", flush=True)
        failed = subprocess.run(command, cwd=WORKSPACE, stdout=sys.stdout, stderr=sys.stderr, env=os.environ,
                                creationflags=NO_WINDOW).returncode or failed
    return failed


if __name__ == "__main__":
    sys.exit(main())
