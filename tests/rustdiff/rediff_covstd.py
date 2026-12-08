"""Re-diff seat covstd (the standard crates' T6 code, `diffs_covstd.py`) against a tag.

    python -X utf8 tests/rustdiff/rediff_covstd.py --reference v0.6.26             # builds first (run.py --build)
    python -X utf8 tests/rustdiff/rediff_covstd.py --reference v0.6.26 --no-build  # binaries already built
    python -X utf8 tests/rustdiff/rediff_covstd.py --reference v0.6.26 --only-mine # diffs_covstd alone

Says which of the Python files the seat's cases port changed between v0.6.26 and the tag (`git diff --stat`), then runs
`diffs_covstd.py` with the compatibility registry's family (its advisory documents are the seat's, in compatdata.py) and
the families that share its files - the notifier, the card and the notice URIs (car-surface), the watcher's App steps
and pieces (car-watcher), the registry's files and views (car-codex), the domain's ids (car-machine) - with the tag as
the reference. Exit 0 only when all of it is equal.
Never runs a real Codex, never raises a toast, never opens the Dashboard, shows no window.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
PORTED = ["src/codex_auto_resume/runtime/app.py", "src/codex_auto_resume/runtime/toasts.py",
          "src/codex_auto_resume/notifier.py", "src/codex_auto_resume/notify.py",
          "src/codex_auto_resume/notice_uris.py", "src/codex_auto_resume/codex_link.py",
          "src/codex_auto_resume/notice_kinds.py", "src/codex_auto_resume/notice_presence.py",
          "src/codex_auto_resume/ui/tray/clicks.py", "src/codex_auto_resume/control",
          "src/codex_auto_resume/compat", "src/codex_auto_resume/domain/ids.py"]
MINE = ("NoticeActionDiff", "WatcherNoticeDiff", "IdsEdgesDiff", "diffs_codex_compat_registry")
SHARING = ("diffs_surface_notifier", "diffs_surface_notify", "diffs_surface_card", "diffs_surface_uris",
           "diffs_watcher_reload", "diffs_watcher_pieces", "diffs_codex_compat_io", "diffs_leaves_domain")


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    parser.add_argument("--no-build", action="store_true", help="use the binaries already built")
    parser.add_argument("--only-mine", action="store_true", help="diffs_covstd alone")
    args = parser.parse_args(argv)
    tag = args.reference
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *PORTED], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("covstd's files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    command = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag]
    if not args.no_build:
        command.append("--build")
    for name in MINE + (() if args.only_mine else SHARING):
        command += ["-k", name]
    done = subprocess.run(command, cwd=ROOT, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
    print("rediff covstd against %s: %s" % (tag, "equal" if done == 0 else "DIFFER"))
    return 0 if done == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
