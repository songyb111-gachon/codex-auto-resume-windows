"""Re-diff the Advanced page's files on Rust (seat page, maintainer Q3 (c)) against a tag: the final's one command for them.

    python -X utf8 tests/rustdiff/rediff_page.py --reference v0.6.26 [--build] [--debug] [FILE ...]

The 48 advanced test files that drive the C# Advanced page through `src/advanced/tests/pagecase.py` (ledger.py's page files)
compile the window, load it in an STA PowerShell that never shows it, and hand it replies made by this edition's bridge in
a home of the test's own (`pagecase.Bridge`: core's `controlcli.serve` over `control.Control` with the advanced plug). On
the proxy lane (CODEX_AR_CORE=rust) that plug's runtime, its state and arming and every forwarded `surfaces.*` are
car-adv's in advserve, so each reply the window reads is made by car-adv; the C# page is the same on both lanes.

Says which files of the page's scope changed between v0.6.26 and the tag, then runs every page file of ledger.py's GREEN
(or the files named) through `ledger.py --run`, ONE FILE AT A TIME, each under the GUI lock where this checkout sits
beside one (`../plans/proof/gui_lock.sh`; a checkout without it runs them directly, as CI does). `--build` builds
advserve first (release; `--debug` builds and uses the debug example). Exit 0 only when every file run is green again.
"""
from __future__ import annotations

import argparse
import importlib.util
import os
import shutil
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
GUI_LOCK = ROOT.parent / "plans" / "proof" / "gui_lock.sh"
SCOPE = ["src/advanced/tests/pagecase.py", "src/advanced/gui", "gui", "src/advanced/src/codex_auto_resume_advanced/surfaces.py",
         "src/advanced/src/codex_auto_resume_advanced/control", "src/codex_auto_resume/controlcli.py",
         "src/codex_auto_resume/control"]


def _ledger():
    spec = importlib.util.spec_from_file_location("rustdiff_advproxy_ledger", HERE / "advproxy" / "ledger.py")
    ledger = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(ledger)
    return ledger


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    parser.add_argument("--build", action="store_true")
    parser.add_argument("--debug", action="store_true", help="the debug build of advserve")
    parser.add_argument("files", nargs="*")
    args = parser.parse_args(argv)
    changed = subprocess.run(["git", "diff", "--stat", BASE, args.reference, "--", *SCOPE], cwd=ROOT,
                             capture_output=True, encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("page scope changed from %s to %s:\n%s" % (BASE, args.reference, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    if args.build:
        subprocess.run(["cargo", "build", "--locked", "-p", "car-adv", "--example", "advserve"]
                       + ([] if args.debug else ["--release"]),
                       cwd=str(ROOT / "src" / "advanced" / "rust"), check=True, creationflags=NO_WINDOW)
    ledger = _ledger()
    files = args.files or sorted(name for name in ledger.GREEN if ledger.page_file(name))
    worst = 0
    # This PC as CI's runner is: no Codex home. car-adv's own default home (inuse.home with nothing told, no CODEX_HOME)
    # is this PC's %USERPROFILE%\.codex, and so is the reference's; a Codex home that is not there keeps both lanes off
    # it (a test that sets CODEX_HOME for its own children still does).
    scratch = tempfile.TemporaryDirectory(prefix="car-rediff-page-")
    environment = dict(os.environ, CODEX_HOME=str(Path(scratch.name) / "no-codex"), CAR_NO_REAL_ENGINE="1")
    for name in files:
        command = [sys.executable, "-X", "utf8", str(HERE / "advproxy" / "ledger.py"), "--run", name]
        command += ["--debug"] if args.debug else []
        if GUI_LOCK.is_file():
            command = [shutil.which("bash") or "bash", GUI_LOCK.as_posix()] + command
        run = subprocess.run(command, cwd=str(ROOT), env=environment,
                             capture_output=True, encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
        lines = [line for line in run.stdout.splitlines() if line.startswith("test_")]
        print("\n".join(lines) or "%s: no answer (exit %d)\n%s" % (name, run.returncode, run.stderr[-2000:]))
        sys.stdout.flush()
        worst = worst or run.returncode or (0 if lines and " GREEN " in lines[0] and "NOT GREEN" not in lines[0] else 1)
    scratch.cleanup()
    print("rediff of the page against %s: %s" % (args.reference, "every file green" if worst == 0 else "NOT GREEN"))
    return worst


if __name__ == "__main__":
    sys.exit(main())
