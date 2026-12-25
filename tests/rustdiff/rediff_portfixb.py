"""Re-diff seat portfixb against a tag: the port differences it closed in core, platform and the host's C#.

    python -X utf8 tests/rustdiff/rediff_portfixb.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_portfixb.py --reference v0.6.26 --no-build

It says, in order: which of the reference files these fixes follow changed between v0.6.26 and the tag (`git diff --stat`,
so a change is seen even where no diff reaches it - a new reader of the Windows languages, a new answer of perform, a new
thread of the hook, the C# launcher's profile folder; the host's rule is tests/install_double.py's, on this branch); then reruns the seat's diffs on the bundled 3.14.10
(WindowsPreferredDiff, ResolveRaisesDiff, DeepDocumentOnTheHookThread, through run.py), its source guards
(test_rust_deep_threads, test_rust_windows_languages), the host's process tests (test_host_shell, through gui_lock.sh)
and its two Rust tests (car-bin's launcher table, car-watcher's watcher API). Exit 0 only when all of them pass; a
changed file is printed, not failed on.
"""
from __future__ import annotations

import argparse
import os
import shutil
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ("src/codex_auto_resume/l10n.py", "src/codex_auto_resume/ui/popup/model.py",
            "src/codex_auto_resume/ui/tray/dashboard.py", "src/codex_auto_resume/homes.py",
            "src/codex_auto_resume/config.py", "src/codex_auto_resume/addremove.py",
            "src/advanced/src/codex_auto_resume_advanced/hook/handler.py", "gui/McpLauncher.cs")
BASE = "v0.6.26"
DIFFS = ("WindowsPreferredDiff", "ResolveRaisesDiff", "DeepDocumentOnTheHookThread")
GUARDS = ("test_rust_deep_threads", "test_rust_windows_languages")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
GUI_LOCK = ROOT.parent / "plans" / "proof" / "gui_lock.sh"
# Git's bash by PATH: a bare "bash" is looked up in System32 first by CreateProcess, and that one is WSL's.
BASH = shutil.which("bash")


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
    diffs = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "--reference-python", "bundled"]
    if not args.no_build:
        diffs.append("--build")
    for pattern in DIFFS:
        diffs += ["-k", pattern]
    results = {"diffs": run(diffs, env=environment)}
    environment["PYTHONPATH"] = os.pathsep.join((str(ROOT / "src"), str(ROOT / "tests")))
    results["guards"] = run([sys.executable, "-X", "utf8", "-m", "unittest", *GUARDS], env=environment)
    host = [sys.executable, "-X", "utf8", "-m", "unittest", "test_host_shell"]
    results["host"] = run([BASH, GUI_LOCK.as_posix()] + host if GUI_LOCK.is_file() and BASH else host, env=environment)
    results["launcher"] = run(["cargo", "test", "--locked", "-p", "car-bin", "--test", "table"], cwd=ROOT / "src" / "rust",
                              env=environment)
    results["watcher api"] = run(["cargo", "test", "--locked", "-p", "car-watcher", "--test", "watcher_api"],
                                 cwd=ROOT / "src" / "rust", env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
