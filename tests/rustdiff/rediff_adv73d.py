"""Re-diff the advanced edition's entry points (S7.3d) against a tag: the one command the v0.6.26 final is checked with.

    python -X utf8 tests/rustdiff/rediff_adv73d.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_adv73d.py                      # reference.TAG

S7.3d wired car-adv-bin's roles and car-adv-host's plug to the v0.6.26 final's entry points. This says, in order: which of
those Python files differ between v0.6.26 and the tag (`git diff --stat`) - hook/handler.py and hook/__init__.py (the
`hook` role, `Hands.live`), courier/__main__.py, courier/resident.py, courier/api.py and courier/telegram.py's defaults
(the `courier` role's world), control/remote.py's `control` (CoreLayer), plug.py's `create`, runtime.py's and arming.py's
defaults (the product's options and Edges), policy.py's `windows_reader`, and core's edition.py (`load`, `plug`) - and
then runs the roles' diff (`diffs_advroles`, run.py builds the advanced core) beside the handler's and the courier's own
(`diffs_advhook_handler`, `diffs_advcourier`) with the tag as the reference (`run.py --build --reference TAG`). Exit 0
only when every diff is equal.

S7.3d2 added the live hands' files (measure.py's `live_*`, the engine modules whose constructors take the defaults
product::worlds fills, the cards' defaults in surfaces.py and control/, report/flow.py's Flow, codex/swap.py and
codex/restart.py's defaults) and the families those seams touch: the report's flow, the turn kinds (steer's home), the
surfaces (measure, measure-verdict).

A changed file is listed, not judged: the diffs are what says whether the port still equals it.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ADVANCED = "src/advanced/src/codex_auto_resume_advanced/"
PORTED = ([ADVANCED + name for name in ("hook/handler.py", "hook/__init__.py", "courier/__main__.py",
                                        "courier/resident.py", "courier/api.py", "courier/telegram.py",
                                        "control/remote.py", "plug.py", "runtime.py", "arming.py", "policy.py",
                                        "measure.py", "surfaces.py", "report/flow.py", "codex/swap.py",
                                        "codex/restart.py", "codex/account.py", "codex/headless.py",
                                        "engine/compact.py", "engine/fallback.py", "engine/headless.py",
                                        "engine/emptyreply.py", "engine/keepgoing.py", "engine/subagent.py",
                                        "engine/goal.py", "engine/opentarget.py", "engine/steer.py", "engine/chat.py",
                                        "engine/markerfree.py", "engine/promptqueue.py", "engine/supervise.py",
                                        "engine/updatecheck.py", "engine/fleet.py", "engine/anchor.py",
                                        "engine/autoswitch.py")]
          + ["src/codex_auto_resume/edition.py"])
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=None)
    args = parser.parse_args(argv)
    tag = args.reference
    if tag is None:
        sys.path[:0] = [str(ROOT / "src"), str(ROOT / "tests")]
        from rustdiff import reference
        tag = reference.TAG
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *PORTED], cwd=ROOT, capture_output=True, encoding="utf-8", errors="replace",
                             creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("ported files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    diffs = subprocess.run([sys.executable, "-X", "utf8", str(HERE / "run.py"), "--build", "--reference", tag, "-k",
                            "diffs_advroles", "-k", "diffs_advhook_handler", "-k", "diffs_advcourier", "-k",
                            "diffs_advreport_flow", "-k", "diffs_advturns", "-k", "diffs_advsurface"], cwd=ROOT, stdin=subprocess.DEVNULL,
                           creationflags=NO_WINDOW).returncode
    print("rediff against %s: diffs %s" % (tag, "equal" if diffs == 0 else "DIFFER"))
    return 0 if diffs == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
