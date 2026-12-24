"""Re-diff seat nt-c against a tag: prompt_queue's After this turn line (PQ), usage_analytics' runtime check (UA) and
Q-B in goal_continuation's M2b word (v0.6.27 beta.2; NARROW-TRY-DESIGN 2.3, 2.6, section 1 C1; DECISIONS.md "The seven
narrowed capabilities").

    python -X utf8 tests/rustdiff/rediff_ntc.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_ntc.py --reference v0.6.26 --no-build

What the seat changes differs from v0.6.26 only where the world keeps local evidence (the product's, the new diffs'
`proof` / CAR_ADVSERVE_LOCAL_PROOFS worlds) or can try the Goal channel; each such answer is an intended difference of
intended.json (ids NTC-*). So it says which reference files the three follow changed between v0.6.26 and the tag, then
reruns on the bundled 3.14.10, through run.py, every advanced family (`diffs_adv*`: the analytics walks and the new
ntc cases, the surfaces with the prompts card, the Goal try's route and surfaces, the proxy) and the intended-difference
rails, then the seat's Rust tests (the analytics and prompt-queue units, the M2b word, tests/ntc_surfaces.rs and
tests/goaltry_surfaces.rs).

Exit 0 only when all pass; a changed file is printed, not failed on.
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
    "arming.py", "statement.py", "measured.py", "autocheck.py", "engine/analytics.py", "codex/tokens.py",
    "control/analytics.py", "control/prompts.py", "engine/promptqueue.py", "state/prompts.py", "runtime.py",
    "engine/goal.py", "state/scoped.py", "locales/en.json")) + ("src/advanced/gui/AdvancedEditor.cs",)
BASE = "v0.6.26"
DIFFS = ("diffs_adv", "ntended")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
GUARDS = ("CAR_NO_REAL_ENGINE", "CAR_NO_REAL_POWER", "CAR_NO_POWER_ACTION", "CAR_NO_REAL_LAUNCH",
          "CAR_NO_REAL_PROCESSES", "CAR_NO_REAL_SECRETS", "CAR_NO_REAL_NETWORK", "CAR_NO_REAL_REGISTRY",
          "CAR_NO_REAL_TOAST", "CAR_NO_REAL_IPC")


def run(command, cwd=ROOT, env=None) -> int:
    return subprocess.run(command, cwd=cwd, env=env, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode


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
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("followed files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    environment = {key: value for key, value in os.environ.items() if key != "CODEX_AR_EDITION"}
    for guard in GUARDS:
        environment.setdefault(guard, "1")
    environment.setdefault("CODEX_AUTO_RESUME_CODEX_EXE", str(ROOT / "no-such-folder" / "codex.exe"))
    diffs = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "--reference-python", "bundled"]
    if not args.no_build:
        diffs.append("--build")
    for pattern in DIFFS:
        diffs += ["-k", pattern]
    results = {"diffs": run(diffs, env=environment)}
    advanced = ROOT / "src" / "advanced" / "rust"
    for name, command in (
            ("car-adv analytics", ["--lib", "engine::analytics"]),
            ("car-adv promptqueue", ["--lib", "engine::promptqueue"]),
            ("car-adv goal", ["--lib", "engine::goal::"]),
            ("car-adv ntc_surfaces", ["--test", "ntc_surfaces"]),
            ("car-adv goaltry_surfaces", ["--test", "goaltry_surfaces"])):
        results[name] = run(["cargo", "test", "--locked", "-p", "car-adv", *command], cwd=advanced, env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
