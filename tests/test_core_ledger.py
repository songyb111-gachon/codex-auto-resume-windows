"""The core proxy's ledger (TESTS-RUST-DESIGN 6 and 8 row 3a): every CORE-LEDGER row is checked against the tree, and the
proxy's table against both sides it joins - the reference's classes and car-harness's Rust.

tests/rustdiff/coreproxy/CORE-LEDGER says, per test file, how many of its test ids passed on the reference lane and on the
Rust lane through the core proxy (ledger.py --run). Rows only grow: FLOOR_ROWS and FLOOR_HELD are raised with each row
and never lowered, as tests/test_surface_ledger.py holds its ceiling. A row leaves only with the forward that made it.

Reads files and imports the reference's store module; starts nothing (no harness, no product program).
"""
from __future__ import annotations

import importlib.util
from pathlib import Path
import re
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
PROXY = ROOT / "tests" / "rustdiff" / "coreproxy"
HARNESS = ROOT / "rust" / "crates" / "car-harness" / "src"
# Raised with each row a seat proves; never lowered (a row leaves only with its forward).
FLOOR_ROWS = 15
FLOOR_HELD = 329


def _load(name: str, path: Path):
    found = sys.modules.get(name)
    if found is None:
        spec = importlib.util.spec_from_file_location(name, path)
        found = importlib.util.module_from_spec(spec)
        sys.modules[name] = found
        spec.loader.exec_module(found)
    return found


def _package():
    """coreproxy/ as the shim loads it (`rustdiff_coreproxy`): importing it starts nothing."""
    found = sys.modules.get("rustdiff_coreproxy")
    if found is None:
        spec = importlib.util.spec_from_file_location("rustdiff_coreproxy", PROXY / "__init__.py",
                                                      submodule_search_locations=[str(PROXY)])
        found = importlib.util.module_from_spec(spec)
        sys.modules["rustdiff_coreproxy"] = found
        spec.loader.exec_module(found)
    return found


class LedgerRowTests(unittest.TestCase):
    def setUp(self):
        self.ledger = _load("rustdiff_coreproxy_ledger", PROXY / "ledger.py")
        self.table = _load("rustdiff_coreproxy_table", PROXY / "table.py")
        self.rows = self.ledger.read_ledger()

    def test_every_row_names_a_test_file_of_the_tree_once_per_edition(self):
        seen = set()
        for row in self.rows:
            self.assertTrue((ROOT / "tests" / row["file"]).is_file(), row["file"])
            self.assertIn(row["edition"], ("standard", "advanced"), row)
            self.assertNotIn((row["file"], row["edition"]), seen, row)
            seen.add((row["file"], row["edition"]))

    def test_every_row_names_a_seat_and_forwards_the_table_has(self):
        seats = {each.seat for each in self.table.MODULES.values()}
        forwarded = {"%s.%s" % (module, name) for module, each in self.table.MODULES.items() for name in each.forwards}
        for row in self.rows:
            self.assertIn(row["seat"], seats, row)
            for name in row["forwards"].split(","):
                self.assertIn(name.strip(), forwarded, row)

    def test_counts_are_held_tests_and_every_differ_is_explained(self):
        for row in self.rows:
            self.assertGreater(row["held"], 0, row)
            explained = [key for key in self.ledger.DIFFERS if key.startswith("tests/%s::" % row["file"])
                         or key.startswith(row["file"][:-3] + ".")]
            self.assertEqual(row["differ"], len(explained), row)

    def test_rows_only_grow(self):
        self.assertGreaterEqual(len(self.rows), FLOOR_ROWS)
        self.assertGreaterEqual(sum(row["held"] for row in self.rows), FLOOR_HELD)

    def test_every_kill_names_a_forward_and_a_test_of_a_ledger_file(self):
        """The mutation kills (ledger.py --faults): a forward counts as held only with a test its fault killed."""
        _package()
        store = importlib.import_module("rustdiff_coreproxy.store")
        files = {row["file"][:-3] for row in self.rows}
        # another area's fault switches are named by its own module (`FAULTS`: codex.py, classify.py)
        switches = {*store.FORWARDED, "open"}
        for row in self.table.MODULES.values():
            for target in row.forwards.values():
                area = importlib.import_module("rustdiff_coreproxy." + target.rpartition(".")[0])
                switches.update(getattr(area, "FAULTS", ()))
        self.assertTrue(self.ledger.KILLS)
        for method, killed in self.ledger.KILLS.items():
            self.assertIn(method, switches)
            self.assertTrue(killed, method)
            for test in killed:
                self.assertIn(test.split(".")[0], files, (method, test))


class TableTests(unittest.TestCase):
    def setUp(self):
        self.table = _load("rustdiff_coreproxy_table", PROXY / "table.py")

    def test_every_forward_names_a_forwarder_of_the_package(self):
        package = _package()
        import importlib
        for module, row in self.table.MODULES.items():
            for name, target in row.forwards.items():
                where, _, attribute = target.rpartition(".")
                found = importlib.import_module(package.__name__ + "." + where)
                self.assertTrue(hasattr(found, attribute), "%s.%s -> %s" % (module, name, target))

    def test_every_forwarded_store_method_is_the_reference_s_and_answered_by_car_store(self):
        """A method forwarded with no arm in car-harness store.rs `operate` would answer AttributeError on Rust alone;
        one the reference's Store does not have would forward nothing."""
        _package()
        store = importlib.import_module("rustdiff_coreproxy.store")
        reference = importlib.import_module("codex_auto_resume.store").Store
        rust = (HARNESS / "store.rs").read_text(encoding="utf-8")
        arms = set(re.findall(r'^\s*"([a-z_]+)"(?:\s*\|\s*"[a-z_]+")*\s*=>', rust, re.M))
        arms |= set(re.findall(r'\|\s*"([a-z_]+)"\s*=>', rust))
        for method in store.FORWARDED:
            self.assertTrue(callable(getattr(reference, method, None)), method)
            self.assertIn(method, arms, method)
        for name in store.TUPLES | store.SETS:
            self.assertIn(name, store.FORWARDED)

    def test_every_area_is_served_and_registered_in_lib_rs(self):
        lib = (HARNESS / "lib.rs").read_text(encoding="utf-8")
        for area, file in self.table.AREAS.items():
            self.assertTrue((HARNESS / file).is_file(), file)
            self.assertIn("pub mod %s;" % file[:-3], lib)
            self.assertIn('Some(("%s", op))' % area, lib)
            self.assertIn("FAULT", (HARNESS / file).read_text(encoding="utf-8"), "%s has no fault switch" % file)

    def test_the_shim_hands_the_table_s_modules_to_the_proxy(self):
        shim = (ROOT / "tests" / "rustdiff" / "shim.py").read_text(encoding="utf-8")
        self.assertIn("core_proxy().patch(module)", shim)
        self.assertIn('"coreproxy" / "table.py"', shim)

    def test_waits_name_only_what_the_reference_has(self):
        for module, row in self.table.MODULES.items():
            reference = importlib.import_module(module)
            for name in row.waits:
                head = name.split(".")[0]
                if head.endswith("*"):
                    continue
                self.assertTrue(hasattr(reference, head), "%s: %s" % (module, name))


import importlib  # noqa: E402 - the reference's modules, loaded where the tests need them


if __name__ == "__main__":
    unittest.main()
