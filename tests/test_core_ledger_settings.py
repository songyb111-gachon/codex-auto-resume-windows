"""The core proxy's settings seat (seat coreproxy-settings, TESTS-RUST-DESIGN 8 row 3c) against the tree: every function its
table rows forward is the reference module's and has an arm in car-harness's Rust, every mutation kill names a forward and a
test of a ledger file, every DIFFER of this seat is explained, and the forwarders' own rules (a value JSON cannot carry exactly
is refused, never converted; a raise of the Rust side is the reference's class) hold.

Reads files and imports the reference's modules; starts nothing (no harness, no product program).
"""
from __future__ import annotations

import enum
import importlib
import importlib.util
from pathlib import Path
import re
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
PROXY = ROOT / "tests" / "rustdiff" / "coreproxy"
HARNESS = ROOT / "src" / "rust" / "crates" / "car-harness" / "src"
SEAT = "coreproxy-settings"
RUST = ("coreproxy_settings.rs", "coreproxy_settings_config.rs", "coreproxy_settings_control.rs")


def _load(name: str, path: Path):
    found = sys.modules.get(name)
    if found is None:
        spec = importlib.util.spec_from_file_location(name, path)
        found = importlib.util.module_from_spec(spec)
        sys.modules[name] = found
        spec.loader.exec_module(found)
    return found


def _package():
    found = sys.modules.get("rustdiff_coreproxy")
    if found is None:
        spec = importlib.util.spec_from_file_location("rustdiff_coreproxy", PROXY / "__init__.py",
                                                      submodule_search_locations=[str(PROXY)])
        found = importlib.util.module_from_spec(spec)
        sys.modules["rustdiff_coreproxy"] = found
        spec.loader.exec_module(found)
    return found


def _settings():
    _package()
    return importlib.import_module("rustdiff_coreproxy.settings")


def _rust() -> str:
    return "\n".join((HARNESS / name).read_text(encoding="utf-8") for name in RUST)


class TableTests(unittest.TestCase):
    def setUp(self):
        self.table = _load("rustdiff_coreproxy_table", PROXY / "table.py")
        self.rows = {module: row for module, row in self.table.MODULES.items() if row.seat == SEAT}

    def test_the_seat_has_its_modules(self):
        self.assertEqual(sorted(self.rows), ["codex_auto_resume.config", "codex_auto_resume.control.policy",
                                              "codex_auto_resume.managed", "codex_auto_resume.ownvalues",
                                              "codex_auto_resume.settings", "codex_auto_resume.settings_schema"])

    def test_every_forward_is_a_name_the_reference_module_holds(self):
        for module, row in self.rows.items():
            reference = importlib.import_module(module)
            for name in row.forwards:
                self.assertTrue(hasattr(reference, name), "%s.%s" % (module, name))

    def test_every_forward_has_a_forwarder_that_installs_itself(self):
        settings = _settings()
        for module, row in self.rows.items():
            for name, target in row.forwards.items():
                where, _, attribute = target.rpartition(".")
                self.assertEqual(where, "settings", target)
                held = getattr(settings, attribute)
                self.assertTrue(callable(getattr(held, "__coreproxy_install__", None)), "%s -> %s" % (name, target))

    def test_every_function_the_python_side_asks_has_an_arm_in_the_rust_side(self):
        source = (PROXY / "settings.py").read_text(encoding="utf-8")
        names = set(re.findall(r'_Function\(\s*"([a-z_.]+)"', source))
        names |= set(re.findall(r'request\(\s*"([a-z_.]+)"', source))
        names |= {"config." + name for name in re.findall(r'_loader\("([a-z_]+)"\)', source)}
        settings = _settings()
        names |= {"config." + name for name in settings.PATH_METHODS} | {"config.paths", "config.version"}
        names |= {"control." + name for name in settings.CONTROL_METHODS}
        rust = _rust()
        self.assertGreater(len(names), 40, names)
        for name in sorted(names):
            literal = name if not name.startswith(("config.", "control.")) else name.split(".", 1)[1]
            self.assertIn('"%s"' % literal, rust, name)

    def test_the_area_is_served_registered_and_has_its_fault_switch(self):
        lib = (HARNESS / "lib.rs").read_text(encoding="utf-8")
        for file in RUST:
            self.assertIn("pub mod %s;" % file[:-3], lib)
        self.assertIn('Some(("settings", op)) => coreproxy_settings::answer(op, request)', lib)
        self.assertEqual(self.table.AREAS["settings"], "coreproxy_settings.rs")
        self.assertIn("FAULT", (HARNESS / "coreproxy_settings.rs").read_text(encoding="utf-8"))


class LedgerTests(unittest.TestCase):
    def setUp(self):
        self.ledger = _load("rustdiff_coreproxy_ledger", PROXY / "ledger.py")
        self.own = _load("rustdiff_coreproxy_settings_ledger", PROXY / "settings_ledger.py")
        self.rows = [row for row in self.ledger.read_ledger() if SEAT in row["seat"].split(",")]

    def test_the_seat_has_rows_and_every_difference_of_a_file_it_holds_is_explained(self):
        self.assertTrue(self.rows)
        for row in self.rows:
            explained = [key for key in self.own.DIFFERS if key.split(".")[0] == row["file"][:-3]]
            # a file another seat's forwards reach too (seat cpint's merge) may differ there as well, explained in
            # ledger.py's DIFFERS: every one of this seat's is in the row's count, and the count is the whole file's
            everyone = [key for key in self.ledger.DIFFERS if key.split(".")[0] == row["file"][:-3]]
            self.assertLessEqual(set(explained), set(everyone), row)
            self.assertEqual(row["differ"], len(everyone), row)

    def test_every_difference_is_a_limit_of_the_proxy_or_a_real_difference_with_its_reason(self):
        for key, (kind, reason) in self.own.DIFFERS.items():
            self.assertIn(kind, ("limit", "differ"), key)
            self.assertGreater(len(reason), 30, key)
            self.assertIn(key.split(".")[0] + ".py", {row["file"] for row in self.ledger.read_ledger()}, key)

    def test_every_kill_names_a_forwarded_function_and_a_test_of_a_ledger_file(self):
        files = {row["file"][:-3] for row in self.rows}
        settings = _settings()
        forwarded = set(re.findall(r'"([a-z_]+\.[A-Za-z_]+)"', (PROXY / "settings.py").read_text(encoding="utf-8")))
        forwarded |= {"control." + name for name in settings.CONTROL_METHODS}
        forwarded |= {"config." + name for name in settings.PATH_METHODS}
        forwarded |= {"config.load_settings", "config.save_settings", "config.update_settings"}
        for name, killed in self.own.KILLS.items():
            self.assertIn(name, forwarded, name)
            self.assertTrue(killed, name)
            for test in killed:
                self.assertIn(test.split(".")[0], files, (name, test))


class ForwarderTests(unittest.TestCase):
    def setUp(self):
        self.settings = _settings()

    def test_a_value_json_cannot_carry_exactly_is_refused_not_converted(self):
        package = _package()
        for value in ((1, 2), {1, 2}, Path("x"), object(), {1: "a"}, [(1, 2)], {"a": b"x"}, 1 + 2j):
            with self.assertRaises(package.Refused, msg=repr(value)):
                self.settings.exact(value)

    def test_a_value_json_carries_exactly_is_the_same_value(self):
        class Word(str, enum.Enum):
            ONE = "one"

        class Number(enum.IntEnum):
            ONE = 1

        value = {"a": [1, 2.5, "x", None, True, {"b": "c"}], "d": float("inf"), "e": 10 ** 30}
        self.assertEqual(self.settings.exact(value), value)
        self.assertEqual(self.settings.exact(Word.ONE), "one")
        self.assertIs(type(self.settings.exact(Number.ONE)), int)
        self.assertIs(type(self.settings.exact(Word.ONE)), str)

    def test_what_the_rust_side_raises_is_the_reference_s_class(self):
        settings = importlib.import_module("codex_auto_resume.settings")
        raised = self.settings.raised({"raised": "SettingsError", "message": "unknown setting: x"})
        self.assertIs(type(raised), settings.SettingsError)
        self.assertEqual(str(raised), "unknown setting: x")
        raised = self.settings.raised({"raised": "Unreadable", "message": "", "reason": "PermissionError",
                                       "transient": True})
        self.assertIs(type(raised), settings.Unreadable)
        self.assertEqual((raised.reason, raised.transient), ("PermissionError", True))
        self.assertIs(type(self.settings.raised({"raised": "RecursionError", "message": ""})), RecursionError)
        self.assertIs(type(self.settings.raised({"raised": "UnicodeEncodeError", "message": ""})), UnicodeEncodeError)
        control = importlib.import_module("codex_auto_resume.control.policy")
        raised = self.settings.raised({"raised": "ControlError", "message": "no", "code": "managed_by_policy"}, control)
        self.assertEqual((type(raised).__name__, str(raised), raised.code), ("ControlError", "no", "managed_by_policy"))
        self.assertIsNone(self.settings.raised({"theme": "dark"}))
        self.assertIsNone(self.settings.raised(["raised", "message"]))

    def test_a_value_that_merely_has_the_two_keys_is_no_raise_unless_it_names_a_class_as_text(self):
        self.assertIsNone(self.settings.raised({"raised": 1, "message": "x"}))

    def test_a_forwarder_binds_the_reference_s_signature_first(self):
        settings = importlib.import_module("codex_auto_resume.settings")
        forwarded = self.settings.forwarder("settings.coerce", settings.coerce)
        with self.assertRaises(TypeError):
            forwarded()
        with self.assertRaises(TypeError):
            forwarded({}, {})
        self.assertIs(forwarded.__wrapped__, settings.coerce)
        self.assertEqual(forwarded.__name__, "coerce")


if __name__ == "__main__":
    unittest.main()
