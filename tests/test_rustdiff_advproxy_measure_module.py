"""The advanced proxy finds the reference's `measure` module before the reference has loaded it.

The reference imports `codex_auto_resume_advanced.measure` only where a measurement runs (`runtime.run_measurement`'s
`from . import measure`), after `surfaces.measure` has refused a bad request. The proxy's bridge commands and
car-adv's `run_measurement` read that module first - its timing constants, what a test replaced - so in
`run.py`'s AdvSurfaceDiff the bridge's `measure {"measurement": "MZ"}`, the scenario's first measurement, raised
KeyError on Rust where the reference answers `invalid_request`. `proxy4b2_measure._module()` imports it then.
"""
from __future__ import annotations

from scripts.build import ref26
import os
from pathlib import Path
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
CREATE_NO_WINDOW = 0x08000000

PROBE = r'''
import sys
sys.path[:0] = [sys.argv[1], sys.argv[2], sys.argv[3]]
from rustdiff.advproxy import proxy4b2_measure
assert proxy4b2_measure.MODULE not in sys.modules, "loaded before the probe asked"
found = proxy4b2_measure._module()
assert found is sys.modules[proxy4b2_measure.MODULE]
assert callable(found.run)
assert proxy4b2_measure._module() is found
print("found")
'''


class MeasureModuleTests(unittest.TestCase):
    def test_the_module_is_imported_when_nothing_loaded_it_yet(self):
        environment = {key: value for key, value in os.environ.items() if key != "CODEX_AR_CORE"}
        done = subprocess.run(
            [sys.executable, "-X", "utf8", "-I", "-B", "-c", PROBE, str(ROOT / "tests"), str(ref26.roots()[0]),
             str(ref26.roots(True)[1])],
            capture_output=True, timeout=120, env=environment, cwd=str(ROOT),
            creationflags=CREATE_NO_WINDOW if os.name == "nt" else 0)
        self.assertEqual(done.returncode, 0, done.stderr.decode("utf-8", "replace")[-2000:])
        self.assertEqual(done.stdout.decode("utf-8", "replace").split(), ["found"])
        ref26.published()  # An isolated child ignores PYTHONDONTWRITEBYTECODE. The archive must still verify.


if __name__ == "__main__":
    unittest.main()
