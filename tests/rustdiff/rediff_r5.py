"""Recheck the Codex reader, app server and their consumers with the released reference."""
from __future__ import annotations

import argparse
import json
import os
import unittest
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
FAMILIES = ("diffs_codex_", "diffs_advcodex_", "diffs_leaves_codex", "diffs_finalport",
            "diffs_portfixa", "diffs_coreport", "diffs_advmeasure_s74b")


def compare_batch(tag: str) -> bool:
    """Check each ordered answer on both sides of the 64-parameter boundary."""
    os.environ["CODEX_AR_REFERENCE"] = tag
    sys.path[:0] = [str(HERE.parents[1] / "src"), str(HERE.parent)]
    from rustdiff import codexdiff, refpython

    refpython.select("bundled")

    class OrderedBatch(codexdiff.CodexBase):
        def test_projection_and_owner_order(self):
            home = self.home("batch")
            ids = [f"0a1b2c3d-0001-7000-8000-{i:012x}" for i in range(1, 68)]
            for i, thread in enumerate(ids):
                file = home.thread(thread, archived=int(i % 13 == 0))
                home.turn(thread, ids[-i-1], error_json='{"codexErrorInfo":"serverOverloaded"}')
                if i % 7 == 0:
                    with file.open("ab") as stream:
                        stream.write(b"{}\n")
            order = ids[::-1] + ["invalid", ids[0], ids[-1]]
            failures = {"method": "latest_failures", "args": [codexdiff.BASE - 1000]}
            scalar = [{"method": "projection", "args": [thread]} for thread in order]
            case = {"home": str(home.root), "ops": scalar + [failures]}
            expected, = self.reference_answers([case])
            self.assertIsNone(expected["open"])
            self.assertIsInstance(expected["results"][-1], list)
            self.assertTrue(expected["results"][-1])
            case["ops"] = [{"method": "@projections", "args": [order]}, failures]
            actual, = self.rust_answers([case])
            self.assertIsNone(actual["open"])
            projections, listing = actual["results"]
            self.assertEqual(json.dumps(projections + [listing]), json.dumps(expected["results"]))

    suite = unittest.defaultTestLoader.loadTestsFromTestCase(OrderedBatch)
    return unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", default="v0.6.26")
    parser.add_argument("--no-build", action="store_true", help="reuse already built release binaries")
    args = parser.parse_args()
    command = [sys.executable, "-X", "utf8", str(HERE / "run.py"),
               "--reference", args.reference, "--reference-python", "bundled"]
    if not args.no_build:
        command.append("--build")
    for family in FAMILIES:
        command.extend(("-k", family))
    status = subprocess.run(command, cwd=HERE.parents[1], stdin=subprocess.DEVNULL,
                          creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0)).returncode
    return status or int(not compare_batch(args.reference))


if __name__ == "__main__":
    sys.exit(main())
