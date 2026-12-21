"""Re-diff seat nu-a2 against a tag: a label of Codex's this version does not know, counted, written in the self-check note
and said once (v0.6.27 beta.2; NO-UPKEEP-PLAN NU5, DECISIONS.md "The no-upkeep plan's questions" Q5).

    python -X utf8 tests/rustdiff/rediff_nua2.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_nua2.py --reference v0.6.26 --no-build

It says, in order: which reference files the change follows changed between v0.6.26 and the tag (`git diff --stat`: the
watch loop and its self-check, the self-check's note and reader, the notifier and its words, the eligibility lists whose words
are told known, the history's passed-over reasons, the dashboard window's line), then reruns on the bundled 3.14.10, through
run.py, the watch loop's scenarios (`diffs_watcher_loop`: every v0.6.26 scenario equal; `diffs_watcher_nu5`: three equal,
two INTENDED), the watcher's other families, the bridge (the status reply's self-check) and the notifier's and notify's
diffs, the classifier's and the readers' diffs, the words and the intended-difference rails, then the seat's Rust tests
(car-codex `unknown`, car-watcher `nu5`, car-policy `nu5_label_note`, car-surface `nu5_notice`, car-control `nu5_status_text`, car-harness
`nu5_label_loop`, car-words `beta`, car-adv `nu5_pointer_words`). Exit 0 only when all pass; a changed file is printed, not
failed on.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = tuple("src/codex_auto_resume/" + name for name in (
    "runtime/loop.py", "runtime/app.py", "domain/public.py", "domain/skips.py", "codex/values.py", "codex/eligibility.py",
    "codex/history.py", "engine/detect.py", "notifier.py", "notify.py", "control/status.py", "l10n.py")) + ("src/gui/DashboardData.cs",)
BASE = "v0.6.26"
DIFFS = ("diffs_watcher", "diffs_bridge", "diffs_surface_notif", "diffs_classify", "diffs_codex", "diffs_leaves_words",
         "ntended")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
GUARDS = ("CAR_NO_REAL_ENGINE", "CAR_NO_REAL_POWER", "CAR_NO_POWER_ACTION", "CAR_NO_REAL_LAUNCH",
          "CAR_NO_REAL_PROCESSES", "CAR_NO_REAL_SECRETS", "CAR_NO_REAL_NETWORK")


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
    for name, package, target in (("car-codex unknown", "car-codex", "--lib"), ("car-policy nu5_label_note", "car-policy", "nu5_label_note"),
                                  ("car-surface nu5_notice", "car-surface", "nu5_notice"),
                                  ("car-control nu5_status_text", "car-control", "nu5_status_text"),
                                  ("car-harness nu5_label_loop", "car-harness", "nu5_label_loop"),
                                  ("car-words beta", "car-words", "--lib")):
        command = ["cargo", "test", "--locked", "-p", package] + (["--test", target] if target != "--lib" else ["--lib"])
        if name in ("car-codex unknown", "car-words beta"):
            command.append("unknown" if "codex" in name else "beta")
        results[name] = run(command, cwd=ROOT / "src" / "rust", env=environment)
    results["car-watcher nu5"] = run(["cargo", "test", "--locked", "-p", "car-watcher", "--lib", "nu5"], cwd=ROOT / "src" / "rust",
                                     env=environment)
    results["car-adv nu5_pointer_words"] = run(
        ["cargo", "test", "--locked", "-p", "car-adv", "--test", "nu5_pointer_words"], cwd=ROOT / "src" / "advanced" / "rust",
        env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
