"""Retain the order and single host read alongside native state, advice and two-app layout checks."""

import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1] / "src" / "rust" / "crates"


class NativeTests(unittest.TestCase):
    def test_the_last_fact_and_note_are_populated_by_a_single_read(self):
        source = (ROOT / "car-window/src/diagnostics/health.rs").read_text(encoding="utf-8")
        self.assertRegex(source, r'"diag.while_waiting",\s*"diag.host_app",\s*\];')
        self.assertRegex(source, r'"diag.state_shared_note",\s*"diag.host_app_note",')
        self.assertIn("Row::add(v, card, KEYS[i]", source)
        self.assertIn("let notes = NOTES.map(", source)
        data = (ROOT / "car-window/src/data.rs").read_text(encoding="utf-8")
        self.assertIn('Self::Host | Self::HostAt(_) => "host-app"', data)
        data = (ROOT / "car-window/src/data/heard.rs").read_text(encoding="utf-8")
        self.assertIn("for r in [Read::Plugin, Read::Access, Read::Host, Read::Compatibility]", data)
        audit = (ROOT / "car-window/src/diagnostics/tests.rs").read_text(encoding="utf-8")
        self.assertIn('"bridge":{"state":"inside","app":"Example B"}', audit)
        self.assertIn('"watcher":{"state":"inside","app":"Example A"}', audit)
        self.assertIn("full(&mut d);", audit.split("fn diagnostics_audit_all_catalogs", 1)[1])
