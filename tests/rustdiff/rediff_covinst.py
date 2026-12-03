"""Re-diff seat covinst's family (the install / update / uninstall code COVERAGE-unreached.md's T3 named) and the
families that share its files, against a tag.

    python -X utf8 tests/rustdiff/rediff_covinst.py --reference v0.6.26

Says which of the Python files the family follows differ between v0.6.26 and the tag (`git diff --stat v0.6.26 TAG`),
then runs `diffs_covinst.py` (registrations through the proof core, the MCP and Stop hook launchers, the kept
uninstaller, the hand-over, the account names) and the families that diff the same files - the command line's install
and uninstall (`diffs_cli`, `diffs_coreport2`), car-platform's registry, shortcut, Apps-entry, hand-over and ACL
probes (`platform_diffs`, `platform_registry_diffs`, `platform_live_diffs`), the launcher (`diffs_stdfix_launcher`)
and the downgrade (`diffs_legacy`) - with the tag as the reference, on the bundled Python
(`run.py --build --reference TAG --reference-python bundled`). Exit 0 only when every diff is equal. Never the real
install, registry, Start menu or a real Codex: each family keeps its own scratch machine and every CAR_NO_REAL_* guard.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ["src/codex_auto_resume/%s.py" % name for name in (
    "commands/install", "startup", "shortcut", "addremove", "win/handover", "win/acl", "win/policykeys",
    "win/userenv", "cli")] + ["scripts/plugin_setup.py", "gui/McpLauncher.cs", "gui/RuntimeChoice.cs",
                              "gui/HookLauncher.cs"]
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
FAMILIES = ("diffs_covinst", "diffs_cli", "diffs_coreport2", "platform_diffs", "platform_registry_diffs",
            "platform_live_diffs", "diffs_stdfix_launcher", "diffs_legacy")


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    parser.add_argument("--reference-python", metavar="bundled|system|PATH", default="bundled")
    parser.add_argument("--only-mine", action="store_true", help="run diffs_covinst alone")
    args = parser.parse_args(argv)
    tag = args.reference
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *FOLLOWED], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("followed files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    command = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--build", "--reference", tag,
               "--reference-python", args.reference_python]
    for family in FAMILIES[:1] if args.only_mine else FAMILIES:
        command += ["-k", family]
    diffs = subprocess.run(command, cwd=ROOT, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
    print("rediff against %s: diffs %s" % (tag, "equal" if diffs == 0 else "DIFFER"))
    return 0 if diffs == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
