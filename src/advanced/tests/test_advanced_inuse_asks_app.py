"""Decision 16 (the maintainer, 2026-12-10; plans/v0627-rust/DECISIONS.md, the answers to the waiting list): the
advanced edition's own discovery (codex/inuse.py backend, where no watcher has told a Codex) asks the app which engine
it runs whenever it runs, as the watcher's first discovery does from then on (tests/test_engine_ask_app.py), so it
finds the engine the watcher would find. With the app closed or an answer that fails, the build in bin, as before.

The pairing and discovery are real; the process list, the identities the pairing confirms, Windows' signature answer
and codex.exe's own answers are stubs (test_signed_engine).

    CODEX_AR_EDITION=advanced PYTHONPATH="src;src/advanced/src;tests" python -m unittest test_advanced_inuse_asks_app
"""
from __future__ import annotations

from pathlib import Path
import sys
import unittest

for _entry in (Path(__file__).resolve().parents[3] / "tests", Path(__file__).resolve().parent):
    if str(_entry) not in sys.path:
        sys.path.insert(0, str(_entry))

from test_engine_moved import STORE_APP, key  # noqa: E402
from test_signed_engine import SignedEngineCase  # noqa: E402
from codex_auto_resume.domain.errors import AdapterError  # noqa: E402
from codex_auto_resume_advanced.codex import inuse  # noqa: E402


class InUseAsksTheAppTests(SignedEngineCase):
    def found(self):
        """What the advanced edition's own discovery finds where no watcher told a Codex (`paths` None)."""
        return inuse.backend(None).codex_exe

    def test_while_the_app_runs_the_engine_it_runs_is_found(self):
        self.serve(self.package)
        self.assertEqual(self.found(), self.package)

    def test_with_the_app_closed_or_its_answer_failing_the_build_in_bin_is_found(self):
        for rows in ([], AdapterError("process_inventory_unavailable"), "two mains"):
            with self.subTest(rows=rows):
                if rows == "two mains":
                    self.serve(self.package)
                    self.rows.append({"pid": 11, "parent": 1, "path": STORE_APP})
                else:
                    self.rows = rows
                before = len(self.codex.builds)
                self.assertEqual(self.found(), self.first.codex_exe)
                self.assertEqual(set(self.codex.builds[before:]), {key(self.first.codex_exe)})


if __name__ == "__main__":
    unittest.main()
