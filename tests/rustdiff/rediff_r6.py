"""Compare the engine's calls and answers with the released reference."""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import unittest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FAMILIES = (
    "EngineTraceDiff", "EnginePlugDiff", "diffs_engine_panics", "diffs_engine_pool",
    "diffs_engine_records", "diffs_engine_channel", "diffs_engine_plug", "diffs_engine_inputs",
    "diffs_engine_returned",
)


def compare_readings(tag: str) -> bool:
    """Ask the actual engine seam, including Caught and the watcher, before tick uses it."""
    os.environ["CODEX_AR_REFERENCE"] = tag
    from rustdiff import codexdiff, core, enginerun, reference, refpython

    refpython.select("bundled")

    class FirstLook(codexdiff.CodexBase):
        def test_first_look_matches_scalar_readings(self):
            home = self.home("batch")
            ids = [f"0a1b2c3d-0001-7000-8000-{i:012x}" for i in range(1, 131)]
            for i, thread in enumerate(ids, 1):
                file = home.thread(thread, archived=int(i % 13 == 0))
                home.turn(thread, ids[-i], error_json='{"codexErrorInfo":"serverOverloaded"}')
                if i % 7 == 0:
                    with file.open("ab") as stream:
                        stream.write(b"{}\n")
            ids.reverse()
            ids[62], ids[64] = "invalid", ids[0]
            ops = [{"method": "projection", "args": [thread]} for thread in ids]
            expected, = self.reference_answers([{"home": str(home.root), "ops": ops}])
            self.assertIsNone(expected["open"])
            # This seam carries the exception class alone.
            readings = [{"raised": item["raised"]} if "raised" in item else item
                        for item in expected["results"]]
            self.assertEqual(len(readings), len(ids))
            self.assertTrue(any(item.get("fresh") is True for item in readings))
            self.assertTrue(any(item.get("fresh") is False for item in readings))
            with core.Harness(reference.scratch_environment(self.profile("rust"))) as harness:
                side = enginerun.RustSide({}, self.profile("state"), home, None,
                                          [codexdiff.BASE], [], [], harness=harness.process)
                try:
                    for size in (0, 1, 2, 65, 130):
                        with self.subTest(size=size):
                            actual = side.call({"op": "projections", "threads": ids[:size]})
                            self.assertEqual(json.dumps(actual), json.dumps(readings[:size]))
                finally:
                    side.close()

    suite = unittest.defaultTestLoader.loadTestsFromTestCase(FirstLook)
    return unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", default="v0.6.26")
    parser.add_argument("--no-build", action="store_true", help="reuse the current release harness")
    parser.add_argument("-k", action="append", help="focus the trace run on these cases")
    args = parser.parse_args()
    sys.path[:0] = [str(ROOT / "src"), str(HERE.parent)]
    from rustdiff import core

    if not args.no_build:
        core.build()
    command = [sys.executable, "-X", "utf8", str(HERE / "run.py"),
               "--reference", args.reference, "--reference-python", "bundled"]
    for family in args.k or FAMILIES:
        command.extend(("-k", family))
    status = subprocess.run(command, cwd=ROOT, stdin=subprocess.DEVNULL,
                          creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0)).returncode
    return status or int(not compare_readings(args.reference))


if __name__ == "__main__":
    sys.exit(main())
