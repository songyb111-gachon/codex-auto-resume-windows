"""Decision 16 (the maintainer, 2026-12-10; plans/v0627-rust/DECISIONS.md, the answers to the waiting list): while the
Codex app runs, discovery asks it which engine it runs.

Beta.3's live acceptance (V9 note 5, docs/rust/GROUNDWORK.md "Seat engname") found the doctor and the live check naming the
command-line engine in bin while the app ran its own from its package, and the watcher taking the app's engine up only
after it saw the app serve it, about 4.6 minutes in: discovery asked the app only where it had been seen serving from
another engine, or where nothing in bin passed. Now the watcher's first discovery and a command's (doctor, status) -
`App.backend()` - and the live check (compat/probes.py `discover`) ask it whenever it runs, so each names the app's
engine from the start. With the app closed, a process list that cannot be read, or an answer that fails, each finds
what it found before, and checks no engine more. The Rust twin is src/rust/crates/car-codex/tests/engask_app_engine.rs.

Here the watcher, the backend, the pairing and discovery are real; the process list, the identities the pairing
confirms and Windows' signature answer are the stubs of test_signed_engine's SignedEngineCase.
"""
from __future__ import annotations

import os
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

from test_engine_moved import STORE_APP, key  # noqa: E402
from test_signed_engine import SignedEngineCase  # noqa: E402
from codex_auto_resume import config  # noqa: E402
from codex_auto_resume.compat import probes  # noqa: E402
from codex_auto_resume.domain.errors import AdapterError  # noqa: E402

ASKED = "the ChatGPT app was asked which Codex server it runs"


class AppEngineCase(SignedEngineCase):
    """The build in bin (X, `self.first`), which passes every check, and the app's package engine (Y, `self.package`),
    signed by OpenAI and passing too."""

    def fresh(self):
        """What a watcher's first discovery and a command (doctor, status) find: App.backend() of an App that has seen
        nothing yet, and the lines it logs."""
        self.app._backend = None
        self.app._elsewhere_seen = frozenset()
        with self.assertLogs(self.app.logger, "INFO") as logged:
            found = self.app.backend()
        return found.codex_exe, "\n".join(logged.output)

    def live(self):
        """What the live check finds (compat/probes.py discover)."""
        backend, _record = probes.discover(self.fixture.home.root)
        return backend.codex_exe if backend is not None else None

    def checked(self, run):
        """The engines `run` ran a check of."""
        before = len(self.codex.builds)
        answer = run()
        return answer, set(self.codex.builds[before:])


class WhileTheAppRunsTests(AppEngineCase):
    def test_the_first_discovery_and_the_doctor_name_the_engine_the_app_runs(self):
        self.serve(self.package)
        found, logged = self.fresh()
        self.assertEqual(found, self.package, "the engine in bin, not the one the app runs")
        self.assertIn(ASKED, logged)
        self.assertIsNotNone(self.paired(), "the app's own server is paired from the start")
        self.assertFalse(self.moved(0), "nothing left to look again for")

    def test_the_live_check_names_the_engine_the_app_runs(self):
        self.serve(self.package)
        self.assertEqual(self.live(), self.package)

    def test_an_app_serving_from_bin_keeps_the_build_in_bin(self):
        self.serve(self.first.codex_exe)
        found, _logged = self.fresh()
        self.assertEqual(found, self.first.codex_exe)
        self.assertEqual(self.live(), self.first.codex_exe)
        self.assertEqual(self.signatures_read, [], "no signature read where the app runs the build in bin")


class AsBeforeTests(AppEngineCase):
    def test_with_the_app_closed_the_build_in_bin_is_found_and_nothing_more_is_checked(self):
        self.rows = []
        (found, logged), engines = self.checked(self.fresh)
        self.assertEqual(found, self.first.codex_exe)
        self.assertNotIn(ASKED, logged)
        self.assertEqual(engines, {key(self.first.codex_exe)})
        found, engines = self.checked(self.live)
        self.assertEqual(found, self.first.codex_exe)
        self.assertEqual(engines, {key(self.first.codex_exe)})

    def test_a_process_list_that_cannot_be_read_finds_the_build_in_bin(self):
        self.rows = AdapterError("process_inventory_unavailable")
        (found, logged), engines = self.checked(self.fresh)
        self.assertEqual(found, self.first.codex_exe)
        self.assertNotIn(ASKED, logged)
        self.assertEqual(engines, {key(self.first.codex_exe)})
        self.assertEqual(self.live(), self.first.codex_exe)

    def test_an_answer_that_fails_finds_the_build_in_bin_and_checks_nothing_more(self):
        # The app runs, but which main is its own cannot be told (two mains): its answer fails.
        self.serve(self.package)
        self.rows.append({"pid": 11, "parent": 1, "path": STORE_APP})
        (found, _logged), engines = self.checked(self.fresh)
        self.assertEqual(found, self.first.codex_exe)
        self.assertEqual(engines, {key(self.first.codex_exe)}, "an engine more checked: longer than before")
        found, engines = self.checked(self.live)
        self.assertEqual(found, self.first.codex_exe)
        self.assertEqual(engines, {key(self.first.codex_exe)})

    def test_an_app_engine_that_fails_its_checks_leaves_the_build_in_bin(self):
        self.codex.failing.add(key(self.package))
        self.serve(self.package)
        found, _logged = self.fresh()
        self.assertEqual(found, self.first.codex_exe)
        self.assertEqual(self.live(), self.first.codex_exe)

    def test_a_named_engine_is_never_second_guessed_and_reads_no_process_list(self):
        self.serve(self.package)
        listed = self.listings
        with patch.dict(os.environ, {config.ENV_CODEX_EXE: str(self.first.codex_exe)}):
            found, logged = self.fresh()
            self.assertEqual(found, self.first.codex_exe)
            self.assertNotIn(ASKED, logged)
            self.assertEqual(self.live(), self.first.codex_exe)
        self.assertEqual(self.listings, listed, "a process list read for a named engine")


if __name__ == "__main__":
    unittest.main()
