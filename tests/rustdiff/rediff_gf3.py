"""Re-diff seat GF3 against a tag: #70's Goal try as a person sees it (v0.6.27 beta) - goal_continuation's statement,
the listing, Diagnostics, the advanced catalogs and the Advanced features page's tried line.

    python -X utf8 tests/rustdiff/rediff_gf3.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_gf3.py --reference v0.6.26 --no-build

It says, in order: which of the reference files these surfaces follow changed between v0.6.26 and the tag (`git diff
--stat`: the registry, arming's statement and listing, the statement catalogs' code, surfaces' diagnostics, the automatic
check's grade, the advanced catalogs and the page), then reruns on the bundled 3.14.10, through run.py, the diffs that
must stay the tag's in a world that cannot try (the arming and words families over every definition, the surfaces, the
plug, the proxy's surfaces) and the one that holds the beta's differences where the world can try
(diffs_advsurface_goaltried, every case an intended entry), with the intended-difference rails; then the Rust tests
(car-adv's registry beta units and `tests/goaltry_surfaces.rs`). Exit 0 only when all pass; a changed file is printed,
not failed on.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PACKAGE = "src/advanced/src/codex_auto_resume_advanced/"
FOLLOWED = tuple(PACKAGE + name for name in (
    "registry.py", "arming.py", "statement.py", "surfaces.py", "autocheck.py", "measured.py", "locales")) + (
    "src/advanced/gui/AdvancedPage.cs",)
BASE = "v0.6.26"
DIFFS = ("diffs_advpolicy", "diffs_advsurface", "diffs_advplug", "GoalTried", "ntended")


def run(command, cwd=ROOT, env=None) -> int:
    return subprocess.run(command, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                          creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0)).returncode


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=None)
    parser.add_argument("--no-build", action="store_true", help="run the diffs on the binaries already built")
    args = parser.parse_args(argv)
    tag = args.reference
    if tag is None:
        sys.path[:0] = [str(ROOT / "src"), str(ROOT / "tests")]
        from rustdiff import reference
        tag = reference.TAG
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *FOLLOWED], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace",
                             creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("followed files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    environment = {key: value for key, value in os.environ.items() if key != "CODEX_AR_EDITION"}
    environment.setdefault("CAR_NO_REAL_ENGINE", "1")
    environment.setdefault("CAR_NO_POWER_ACTION", "1")
    environment.setdefault("CODEX_AUTO_RESUME_CODEX_EXE", str(ROOT / "no-such-folder" / "codex.exe"))
    diffs = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "--reference-python", "bundled"]
    if not args.no_build:
        diffs.append("--build")
    for pattern in DIFFS:
        diffs += ["-k", pattern]
    results = {"diffs": run(diffs, env=environment)}
    results["car-adv registry beta"] = run(
        ["cargo", "test", "--locked", "-p", "car-adv-policy", "--lib", "beta_tests"],
        cwd=ROOT / "src" / "advanced" / "rust", env=environment)
    results["car-adv surfaces"] = run(
        ["cargo", "test", "--locked", "-p", "car-adv", "--test", "goaltry_surfaces"],
        cwd=ROOT / "src" / "advanced" / "rust", env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
