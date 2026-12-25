"""Re-run seat core5 (gate check 2: the LEFT rows Integration 16 named, and the alpha's CI reds at 96a73f898) against a
tag: the final's one command.

    python -X utf8 tests/rustdiff/rediff_core5.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_core5.py --soak            # also the soak's five-minute self-check (~6 min)

It says which of the reference files the seat's seams stand in for differ between v0.6.26 and the tag (`git diff --stat
v0.6.26 TAG`): the App's refresh and its writes, the engine's adopted quiet windows, the command line's status, doctor,
cancel and install, the edition, the popup renderer's colours. Then the Python lane's own tests of the seams
(test_rust_proxy_harness, test_launcher_provenance), and on the Rust core (tests/rustdiff/rust_lanes.py --files, both
workspaces' release builds and the advanced example stub needed) the files the seat made pass, standard and advanced.
test_cli's DiscoveryTests reads CODEX_AUTO_RESUME_CODEX_EXE, which every seat's run keeps at a missing path and the lanes
leave unset: its two tests are the one allowed failure here (docs/rust/GROUNDWORK.md "Seat core5"). The GUI file the seat
made pass, test_surface_parity, runs through plans/proof/gui_lock.sh and is printed here, not run. Exit 0 only when all
pass. Every lane guard is set, as every Rust seat's run.
"""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
STOOD_FOR = ["src/codex_auto_resume/app.py", "src/codex_auto_resume/engine/options.py", "src/codex_auto_resume/managed.py",
             "src/codex_auto_resume/cli.py", "src/codex_auto_resume/commands/install.py",
             "src/codex_auto_resume/commands/status.py",
             "src/codex_auto_resume/edition.py", "src/codex_auto_resume/ui/popup/renderer.py",
             "tests/test_managed.py", "tests/test_app_server_surfaces.py", "tests/test_watcher_health.py",
             "tests/test_cli.py", "tests/test_edition.py", "tests/test_community_file.py"]
STANDARD = ["test_managed", "test_app_server_surfaces", "test_watcher_health", "test_settings_unreadable",
            "test_tray_cards", "test_launcher_provenance", "test_rust_proxy_harness", "test_edition"]
ADVANCED = ["tests/test_edition.py", "tests/test_rust_proxy_harness.py", "src/advanced/tests/test_advanced_keep_on.py",
            "src/advanced/tests/test_advanced_arming.py"]
LEFT = {"test_cli": {"test_cli.DiscoveryTests.test_discovery_requires_single_compatible_binary",
                     "test_cli.DiscoveryTests.test_a_refusal_names_the_checks_that_failed_and_no_version"}}
GUI = "bash plans/proof/gui_lock.sh python -X utf8 tests/rustdiff/rust_lanes.py --lane standard --files " \
      "tests/test_surface_parity.py"
GUARDS = ("CAR_NO_REAL_ENGINE", "CAR_NO_POWER_ACTION", "CAR_NO_REAL_POWER", "CAR_NO_REAL_LAUNCH", "CAR_NO_REAL_PROCESSES",
          "CAR_NO_REAL_SECRETS", "CAR_NO_REAL_NETWORK", "CAR_NO_REAL_IPC")


def failed_tests(document: dict) -> set:
    """The test ids (a subtest's base id) that did not pass."""
    return {key.split(" ", 1)[0] for key, word in (document.get("outcomes") or {}).items()
            if word not in ("pass", "skip", "expected-failure")}


def lane(edition: str, paths, environment, outcomes=None) -> int:
    return subprocess.run([sys.executable, "-X", "utf8", str(HERE / "rust_lanes.py"), "--lane", edition, "--files",
                           *paths] + (["--outcomes", outcomes] if outcomes else []),
                          cwd=ROOT, env=environment, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    parser.add_argument("--soak", action="store_true", help="also test_rustdiff_soak (its self-check: ~6 minutes)")
    args = parser.parse_args(argv)
    tag = args.reference
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *STOOD_FOR], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("reference files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    with tempfile.TemporaryDirectory(prefix="car-rediff-core5-") as scratch:
        environment = dict(os.environ, CODEX_AUTO_RESUME_CODEX_EXE=str(Path(scratch) / "no-codex" / "codex.exe"),
                           CAR_NO_REAL_REGISTRY=str(Path(scratch) / "registry"),
                           CAR_NO_REAL_TOAST=str(Path(scratch) / "toasts.txt"), **{name: "1" for name in GUARDS})
        for name in ("CODEX_AR_CORE", "CODEX_AR_EDITION", "PYTHONPATH"):
            environment.pop(name, None)
        python = subprocess.run([sys.executable, "-X", "utf8", "-m", "unittest", "test_rust_proxy_harness",
                                 "test_launcher_provenance"], cwd=ROOT,
                                env=dict(environment, PYTHONPATH=os.pathsep.join(("src", "tests"))),
                                stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
        names = STANDARD + (["test_rustdiff_soak"] if args.soak else [])
        standard = lane("standard", ["tests/%s.py" % name for name in names], environment)
        advanced = lane("advanced", ADVANCED, dict(environment, CODEX_AR_EDITION="advanced"))
        left_ok = True
        for name, allowed in LEFT.items():
            record = str(Path(scratch) / ("%s.json" % name))
            lane("standard", ["tests/%s.py" % name], environment, record)
            try:
                document = json.loads(Path(record).read_text(encoding="utf-8"))
            except (OSError, ValueError):
                document = {}
            unexpected = sorted(failed_tests(document) - allowed)
            for test in unexpected:
                print("%s: not allowed here: %s" % (name, test))
            left_ok = left_ok and bool(document.get("outcomes")) and not unexpected
    print("rediff against %s: python lane %s, rust core standard %s, advanced %s, %s %s" % (
        tag, "OK" if python == 0 else "FAILED", "OK" if standard == 0 else "FAILED", "OK" if advanced == 0 else "FAILED",
        " and ".join(LEFT), "OK (only DiscoveryTests, the missing engine path)" if left_ok else "FAILED"))
    print("the GUI file, through the GUI lock: %s" % GUI)
    return 0 if python == 0 and standard == 0 and advanced == 0 and left_ok else 1


if __name__ == "__main__":
    sys.exit(main())
