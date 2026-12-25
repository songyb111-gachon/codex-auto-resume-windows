"""Re-diff seat GF1 against a tag: P23's core seam (v0.6.27 beta, #70's Goal try, verify and fall back).

    python -X utf8 tests/rustdiff/rediff_gf1.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_gf1.py --reference v0.6.26 --no-build

It says, in order: which of the reference files the seam follows changed between v0.6.26 and the tag (`git diff --stat`:
the plug's interface and words, the watch, the withdrawal tables, the store's release and the downgrade), then reruns
on the bundled 3.14.10, through run.py, the diffs that must stay the tag's with the NULL plug - the engine's traces
(the corpus and the walks, with and without a scripted plug that never wants P23), the plug's tables (PLUG_API 9 its one
named intended difference) - and GF1's own: P23 taken back through car-engine and v0.6.26 settling that world as the beta
does (diffs_engine_channel); then the Rust tests of the seam (car-policy's beta table and `Guarded::verify`, car-machine's
beta table, car-scheduler's watch over a stub plug, car-words' beta words). Exit 0 only when all of them pass; a
changed file is printed, not failed on.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ("src/codex_auto_resume/domain/plug.py", "src/codex_auto_resume/domain/plugwords.py",
            "src/codex_auto_resume/domain/public.py", "src/codex_auto_resume/domain/reason_vocabulary.py",
            "src/codex_auto_resume/engine/reconcile.py", "src/codex_auto_resume/engine/foropen.py",
            "src/codex_auto_resume/engine/tosession.py", "src/codex_auto_resume/store/claims.py",
            "src/codex_auto_resume/store/downgrade.py", "tests/codexsim.py")
BASE = "v0.6.26"
DIFFS = ("EngineTraceDiff", "EnginePlugDiff", "PlugDiff", "ChannelTakeBack")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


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
    environment.setdefault("CAR_NO_REAL_ENGINE", "1")
    environment.setdefault("CAR_NO_POWER_ACTION", "1")
    diffs = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "--reference-python", "bundled"]
    if not args.no_build:
        diffs.append("--build")
    for pattern in DIFFS:
        diffs += ["-k", pattern]
    results = {"diffs": run(diffs, env=environment)}
    for name, command in (("plug beta", ["-p", "car-policy", "--lib", "plug::beta"]),
                          ("vocab beta", ["-p", "car-machine", "--lib", "vocab_beta"]),
                          ("watch channel", ["-p", "car-scheduler", "--test", "channel"]),
                          ("words beta", ["-p", "car-words", "--lib", "beta"])):
        results[name] = run(["cargo", "test", "--locked", *command], cwd=ROOT / "src" / "rust", env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
