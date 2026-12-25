"""The Rust side's own past causes put back, each found by the general checks (v0.6.28, the fast check's part A).

Each cause that a 24-hour run or the app in use found in the Rust core is put back into a scratch copy of the sources, behind a
switch of its own (the variable CAR_PLANT), and the checks that repeat everything (src/rust/crates/car-harness/tests/repeat, both
editions') must fail and name it. The repository is never changed and the copy is deleted with its folder; the build goes to
a folder of its own that is kept, so a second run compiles only what changed.

    python -X utf8 tests/repeatcheck/repeatrust.py [--plant NAME ...] [--edition advanced] [--target FOLDER]
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FLAGS = getattr(subprocess, "CREATE_NO_WINDOW", 0) | getattr(subprocess, "BELOW_NORMAL_PRIORITY_CLASS", 0)
ASKED = '!std::env::var_os("CAR_PLANT").is_some_and(|plant| plant == "%s")'

STANDARD, ADVANCED = ("src/rust", "car-harness"), ("src/advanced/rust", "car-adv")
# Each cause: the workspace and test that meets it, what that run is told, the file, the text that is there once, what takes
# its place (%s is the question whether the fault is off), and what the check must say.
PLANTS = {
    # SQLite's default page cache of 2 MiB for the state, which fills as the state file grows.
    "state-cache": (STANDARD, "repeat_days", {"CAR_REPEAT_ONLY": "days", "CAR_REPEAT_DAYS": "2"},
                    "src/rust/crates/car-store/src/session.rs", '    cap_page_cache(&connection, "main")?;\n',
                    '    if %s {\n        cap_page_cache(&connection, "main")?;\n    }\n', r"WRONG: sqlite"),
    # The same for the advanced edition's own state, attached to the core's connection.
    "attached-cache": (ADVANCED, "repeat_days", {"CAR_REPEAT_ONLY": "days", "CAR_REPEAT_DAYS": "2"},
                       "src/rust/crates/car-store/src/ledger.rs", "        let _ = crate::session::cap_page_cache(connection, name);\n",
                       "        if %s {\n            let _ = crate::session::cap_page_cache(connection, name);\n        }\n",
                       r"WRONG: sqlite"),
    # The app server's lines, every one kept.
    "said": (STANDARD, "repeat_engine", {"CAR_REPEAT_ONLY": "event-app-server-says"},
             "src/rust/crates/car-codex/src/appserver/mod.rs", "    kept.drain(..extra);\n",
             "    if %s {\n        kept.drain(..extra);\n    }\n", r"kept: event-app-server-says.*car_codex::appserver::said"),
}


class CheckError(RuntimeError):
    pass


def copied(folder: Path) -> Path:
    """The tracked sources and what is new beside them, without any build's folder."""
    listed = subprocess.run(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], cwd=ROOT, capture_output=True,
                            check=True, creationflags=FLAGS).stdout.decode("utf-8").split("\0")
    tree = folder / "tree"
    for name in listed:
        if name and (ROOT / name).is_file() and not name.startswith(("docs/", "assets/", ".github/")):
            (tree / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / name, tree / name)
    return tree


def put_back(tree: Path) -> None:
    for name, (_where, _test, _told, file, there, then, _said) in PLANTS.items():
        text = (tree / file).read_text(encoding="utf-8")
        if text.count(there) != 1:
            raise CheckError("%s: its place in %s is there %d times, not once" % (name, file, text.count(there)))
        (tree / file).write_text(text.replace(there, then % (ASKED % name)), encoding="utf-8", newline="\n")


def run(tree: Path, target: Path, name: str, plant: bool = True) -> tuple:
    """(what the check said, the seconds it took, whether it failed): the cause `name` met by its check, or the same run without it."""
    (workspace, crate), test, told, *_ = PLANTS[name]
    environ = dict(os.environ, CARGO_PROFILE_TEST_OPT_LEVEL="2", CARGO_TARGET_DIR=str(target / workspace.replace("/", "-")), **told)
    environ.pop("CAR_PLANT", None)
    if plant:
        environ["CAR_PLANT"] = name
    built = subprocess.run(["cargo", "test", "--locked", "-p", crate, "--test", test, "--no-run"], cwd=tree / workspace, env=environ,
                           capture_output=True, encoding="utf-8", errors="replace", creationflags=FLAGS)
    if built.returncode != 0:
        raise CheckError(built.stderr[-4000:])
    began = time.monotonic()
    done = subprocess.run(["cargo", "test", "--locked", "-p", crate, "--test", test, "--", "--nocapture"], cwd=tree / workspace,
                          env=environ, capture_output=True, encoding="utf-8", errors="replace", creationflags=FLAGS)
    return done.stdout + done.stderr, time.monotonic() - began, done.returncode != 0


def check(names, target: Path) -> list[str]:
    wrong = []
    with tempfile.TemporaryDirectory(prefix="car-repeatrust-") as folder:
        tree = copied(Path(folder))
        put_back(tree)
        for name in names:
            said, seconds, failed = run(tree, target, name)
            found = re.search(PLANTS[name][6], said, re.S)
            line = said[found.start():].split("\n", 1)[0][:300] if found else ""
            print("%-15s %s in %.0f s: %s" % (name, "caught" if failed and found else "NOT CAUGHT", seconds, line), flush=True)
            if not (failed and found):
                wrong.append("%s was put back and not found:\n%s" % (name, said[-3000:]))
    return wrong


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--plant", action="append", choices=tuple(PLANTS))
    parser.add_argument("--edition", choices=("standard", "advanced"), help="the causes that edition's checks meet")
    parser.add_argument("--target", type=Path, default=ROOT / "src" / "rust" / "target" / "repeatrust", help="the build's own folder")
    options = parser.parse_args(argv)
    named = options.plant or [name for name, plant in PLANTS.items()
                              if options.edition is None or (plant[0] is ADVANCED) == (options.edition == "advanced")]
    # Not resolved: a target folder reached through a junction (this PC's is on another drive) stays inside the tree, where
    # the advanced edition finds its words from its program's path (car_adv::product::project_root).
    wrong = check(named, options.target.absolute())
    print("\n\n".join(wrong) if wrong else "every past cause put back was found")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
