"""The loader's and the installer's proofs, on the files a release publishes.

    python tests/release_proofs.py --dist build/dist

rust.yml's package job runs these proofs on files of a build of its own, and what release.yml publishes is another build's:
on two runners whose linkers differ the two are not the same bytes (docs/CONTRIBUTING.md). So release.yml's build job runs
them again, on the four files it is about to keep and on the programs packed in them: both setup programs' resources, their
archives and every program of those (LinkedWindowTests), the DLLs each setup program loads (NativeCarrierLoaderTests), and an
installation, its update, repair and removal on scratch homes (test_rust_install, test_installer_blocked_program). The rest
of the package job's step reads archives of stand-ins or is a step of the build job already.

A skipped proof is a failure here: where these run, everything they read was just built. Not a test module: `python -m
unittest` does not run it.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
PROOFS = ("test_rust_release.LinkedWindowTests", "test_rust_release.NativeCarrierLoaderTests",
          "test_rust_install", "test_installer_blocked_program")


def load(proofs=PROOFS) -> unittest.TestSuite:
    """The proofs, with the folders `python -m unittest` at the root and its PYTHONPATH of "src;tests" give the package job."""
    for folder in (ROOT, ROOT / "src", ROOT / "tests"):
        if str(folder) not in sys.path:
            sys.path.insert(0, str(folder))
    return unittest.TestLoader().loadTestsFromNames(proofs)


def main(argv=None, proofs=PROOFS) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--dist", required=True, help="the folder of the two archives and the two setup programs")
    options = parser.parse_args(argv)
    os.environ["CAR_RELEASE_DIST"] = str(Path(options.dist).resolve())
    result = unittest.TextTestRunner(verbosity=2).run(load(proofs))
    for test, reason in result.skipped:
        print("not proven: %s was skipped (%s)" % (test, reason))
    return 0 if result.testsRun and result.wasSuccessful() and not result.skipped else 1


if __name__ == "__main__":
    sys.exit(main())
