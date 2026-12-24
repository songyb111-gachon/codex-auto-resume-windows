"""Re-diff seat nu-c against a tag: an engine trusted by the Codex app package's signer (NO-UPKEEP-PLAN NU8) and the
store's claim ledger and errand guard held to the reference (COVERAGE.md T2 #1 and #4).

    python -X utf8 tests/rustdiff/rediff_nu_c.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_nu_c.py --reference v0.6.26 --no-build

It says which reference files these follow changed between v0.6.26 and the tag (`git diff --stat`: the pairing's signer
rule, the signature reader, the package folders, the engine checks; the ledger, the plug's claims and the plug's guard),
then reruns on the bundled 3.14.10, through run.py, the seat's two families (`diffs_codex_nu8`, `diffs_store_ledger`),
every family the signer rule reaches (the pairing and the transport, the compatibility readers, the final port's
engine cases, the advanced automatic check), the store's own diffs and the intended-difference rails, then the seat's
Rust tests (car-codex `nu8_package_signer`, car-store `nu_c_ledger_statements`). Exit 0 only when all pass; a changed
file is printed, not failed on.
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
PACKAGE = "src/codex_auto_resume/"
FOLLOWED = tuple(PACKAGE + name for name in (
    "codex/pairing.py", "win/authenticode.py", "win/kernel.py", "codex/transport.py", "config.py",
    "store/ledger.py", "store/plugclaims.py", "domain/plug.py"))
BASE = "v0.6.26"
DIFFS = ("diffs_codex_nu8", "diffs_store_ledger", "diffs_codex_appserver", "diffs_codex_compat", "diffs_finalport",
         "diffs_advcodex_autocheck", "diffs_store", "ntended")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
GUARDS = ("CAR_NO_REAL_ENGINE", "CAR_NO_REAL_POWER", "CAR_NO_POWER_ACTION", "CAR_NO_REAL_LAUNCH",
          "CAR_NO_REAL_PROCESSES", "CAR_NO_REAL_SECRETS", "CAR_NO_REAL_NETWORK", "CAR_NO_REAL_IPC")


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
    # corefix's stand-ins refuse "1": the registry's is a folder, the toast's a file, both scratch.
    scratch = Path(tempfile.mkdtemp(prefix="rediff-nu-c-"))
    environment.setdefault("CAR_NO_REAL_REGISTRY", str(scratch / "registry"))
    environment.setdefault("CAR_NO_REAL_TOAST", str(scratch / "toasts.log"))
    environment.setdefault("CODEX_AUTO_RESUME_CODEX_EXE", str(ROOT / "no-such-folder" / "codex.exe"))
    diffs = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "--reference-python", "bundled"]
    if not args.no_build:
        diffs.append("--build")
    for pattern in DIFFS:
        diffs += ["-k", pattern]
    results = {"diffs": run(diffs, env=environment)}
    results["car-codex nu8_package_signer"] = run(
        ["cargo", "test", "--locked", "-p", "car-codex", "--test", "nu8_package_signer"], cwd=ROOT / "src" / "rust",
        env=environment)
    results["car-store nu_c_ledger_statements"] = run(
        ["cargo", "test", "--locked", "-p", "car-store", "--test", "nu_c_ledger_statements"], cwd=ROOT / "src" / "rust",
        env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
