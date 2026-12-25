"""Re-run the soak's self-check against a tag: the one command it is checked with again.

    python -X utf8 tests/rustdiff/rediff_soak.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_soak.py --reference <a later tag of the archived repository>

The soak (tests/rustdiff/soak.py) holds the Python watcher of the tag and the Rust watcher to one scripted day of events
on a scratch home: the same answers, no crash, memory flat. It was built on the v0.6.26 final. This lists which of the files
a running watcher stands on differ between v0.6.26 and the tag (`git diff --stat`, so a change is seen even where nothing
else reaches it): the loop and its app (runtime/), the engine and the continuation it sends, the pairing that finds the
app's server, the transport that sends and the app-server helper, the store, the named events, the process lookups, the
settings the script changes, and the Codex readers. Then it runs the five-minute self-check (`--hours 0.08`) twice, one
after the other: the tag's Python watcher (`--reference TAG`, on the bundled Python 3.14.10) and the Rust watcher of this
tree. Exit 0 only when both are answered and flat; a changed file is printed, not failed on - the self-check decides.
Each takes about five and a half minutes.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]

FOLLOWED = tuple("src/codex_auto_resume/" + each for each in (
    "runtime", "engine", "continuation.py", "settings.py", "codex/pairing.py", "codex/transport.py", "codex/appserver.py",
    "codex/usage.py", "codex/layout.py", "codex/history.py", "codex/schema.py", "codex/paths.py", "store", "win/sync.py",
    "win/inventory.py", "win/kernel.py", "config.py", "machine.py", "failures.py", "logbook.py", "memguard.py"))
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    parser.add_argument("--report-dir", default=None, help="where the two reports go (default: a folder of the system's temporary one)")
    args = parser.parse_args(argv)
    tag = args.reference
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *FOLLOWED], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("followed files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    report_dir = args.report_dir or tempfile.mkdtemp(prefix="car-soak-rediff-")
    # The Rust side: car_core.dll of this tree, built as run.py --build builds it (CARGO_BUILD_JOBS 4 unless set).
    built = subprocess.run(["cargo", "build", "--release", "--locked", "-p", "car-host"], cwd=ROOT / "src" / "rust",
                           env=dict(os.environ, CARGO_BUILD_JOBS=os.environ.get("CARGO_BUILD_JOBS", "4")),
                           stdin=subprocess.DEVNULL, creationflags=NO_WINDOW)
    if built.returncode != 0:
        print("cargo build -p car-host failed")
        return 2
    codes = {}
    for engine in ("python", "rust"):
        command = [sys.executable, "-X", "utf8", str(HERE / "soak.py"), "--engine", engine, "--hours", "0.08", "--drain", "60",
                   "--report-dir", report_dir]
        if engine == "python":
            command += ["--reference", tag]
        codes[engine] = subprocess.run(command, cwd=ROOT, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
    for engine, code in codes.items():
        print("rediff against %s: the %s watcher's self-check %s" % (tag, engine, "answered and flat" if code == 0 else "FAILED"))
    print("reports in %s" % report_dir)
    return 0 if not any(codes.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
