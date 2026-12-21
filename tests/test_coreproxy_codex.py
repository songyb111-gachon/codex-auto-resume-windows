"""The core proxy's codex area (seat cpcodex, TESTS-RUST-DESIGN 8 row 3b) against both sides it joins: every forwarded
name is the reference's, every call it makes has an arm in car-harness, and every fault switch it lists is one
car-harness coreproxy_codex.rs answers to.

Reads files and imports the reference's modules; starts nothing (no harness, no product program).
"""
from __future__ import annotations

import importlib
import importlib.util
from pathlib import Path
import re
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
PROXY = ROOT / "tests" / "rustdiff" / "coreproxy"
HARNESS = ROOT / "src" / "rust" / "crates" / "car-harness" / "src"
AREA = ("codex", "classify", "compat")


def _package():
    found = sys.modules.get("rustdiff_coreproxy")
    if found is None:
        spec = importlib.util.spec_from_file_location("rustdiff_coreproxy", PROXY / "__init__.py",
                                                      submodule_search_locations=[str(PROXY)])
        found = importlib.util.module_from_spec(spec)
        sys.modules["rustdiff_coreproxy"] = found
        spec.loader.exec_module(found)
    return found


def _arms(*files) -> set:
    found = set()
    for name in files:
        text = (HARNESS / name).read_text(encoding="utf-8")
        found |= set(re.findall(r'^\s*"([A-Za-z_.]+)"(?:\s*\|\s*"[A-Za-z_.]+")*\s*=>', text, re.M))
        found |= set(re.findall(r'\|\s*"([A-Za-z_.]+)"\s*=>', text))
    return found


class CodexAreaTests(unittest.TestCase):
    def setUp(self):
        package = _package()
        self.modules = {name: importlib.import_module(package.__name__ + "." + name) for name in AREA}
        table = sys.modules.get("rustdiff_coreproxy_table") or importlib.import_module(package.__name__ + ".table")
        self.rows = {module: row for module, row in table.MODULES.items() if row.seat == "cpcodex"}

    def test_every_reader_is_the_reference_s_and_answered_by_car_harness_codex_rs(self):
        from codex_auto_resume.codex import LocalSource
        arms = _arms("codex.rs")
        for name in self.modules["codex"].READERS:
            self.assertTrue(callable(getattr(LocalSource, name, None)), name)
            self.assertIn(name, arms, "car-harness codex.rs `run` has no arm for %s" % name)

    def test_every_function_forwarded_names_a_case_car_harness_has(self):
        arms = _arms("codex.rs", "classify.rs", "coreproxy_codex_compat.rs")
        for area in AREA:
            for each in getattr(self.modules[area], "FUNCTIONS", ()):
                self.assertIn(each.call, arms, "%s: no car-harness case %s" % (area, each.call))

    def test_every_row_forwards_a_callable_of_its_module_through_a_forwarder_of_the_area(self):
        self.assertTrue(self.rows)
        for module, row in self.rows.items():
            reference = importlib.import_module(module)
            for name, target in row.forwards.items():
                self.assertTrue(callable(getattr(reference, name, None)), "%s.%s" % (module, name))
                where, _, attribute = target.rpartition(".")
                self.assertIn(where, AREA, target)
                self.assertTrue(hasattr(self.modules[where], attribute), target)

    def test_the_fault_switches_are_the_names_coreproxy_codex_rs_makes(self):
        rust = (HARNESS / "coreproxy_codex.rs").read_text(encoding="utf-8")
        self.assertIn('format!("codex.{op}.{method}")', rust)
        self.assertIn("FAULT", rust)
        names = [name for area in AREA for name in getattr(self.modules[area], "FAULTS", ())]
        self.assertEqual(len(names), len(set(names)))
        for name in names:
            self.assertRegex(name, r"^codex\.(open|call\.[a-z_]+|chains\.(get|extend)|fn\.[a-z]+\.[a-z_]+)$")

    def test_the_area_is_registered_once(self):
        lib = (HARNESS / "lib.rs").read_text(encoding="utf-8")
        self.assertEqual(lib.count('Some(("codex", op)) => coreproxy_codex::answer(op, request)'), 1)
        self.assertIn("pub mod coreproxy_codex_compat;", lib)


if __name__ == "__main__":
    unittest.main()
