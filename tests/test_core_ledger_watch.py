"""The core proxy's watcher-side seat (seat watchproxy, plans/v0627-rust/WATCHPROXY.md) against the tree: every function
its table rows forward has a case in car-harness, its families are registered with their fault switch, every mutation
kill names a forward and a test of a ledger file, every DIFFER of this seat is explained, and the forwarders' own rules
(what JSON, car-words or car-control cannot be handed is refused, never converted or answered in Python) hold.

Reads files and imports the reference's modules; starts nothing (no harness, no product program).
"""
from __future__ import annotations

import importlib
import importlib.util
import inspect
from pathlib import Path
import re
import sys
import types
import unittest

ROOT = Path(__file__).resolve().parents[1]
PROXY = ROOT / "tests" / "rustdiff" / "coreproxy"
HARNESS = ROOT / "src" / "rust" / "crates" / "car-harness" / "src"
SEAT = "watchproxy"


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




def _words():
    _package()
    return importlib.import_module("rustdiff_coreproxy.words")


class WordsTests(unittest.TestCase):
    """Group 2: l10n's row forwards every function words.py names to a case the harness has, and its refusals hold."""

    def setUp(self):
        self.table = _load("rustdiff_coreproxy_table", PROXY / "table.py")
        self.words = _words()
        self.package = sys.modules["rustdiff_coreproxy"]
        sent = []
        self.sent = sent
        original = self.package.PIPE.request
        self.package.PIPE.request = lambda *args, **kwargs: sent.append((args, kwargs)) or {"ok": None}
        self.addCleanup(setattr, self.package.PIPE, "request", original)
        self.l10n = importlib.import_module("codex_auto_resume.l10n")

    def _installed(self, name):
        reference = getattr(self.l10n, name)
        reference = getattr(reference, "__wrapped__", reference)
        target = self.words.L10N[name].rpartition(".")[2]
        return getattr(self.words, target).__coreproxy_install__(reference)

    def test_the_row_forwards_what_words_py_names_and_each_case_exists(self):
        row = self.table.MODULES["codex_auto_resume.l10n"]
        self.assertEqual(row.seat, SEAT)
        self.assertEqual(row.forwards, self.words.L10N)
        rust = (HARNESS / "leaves" / "words.rs").read_text(encoding="utf-8")
        rust += (HARNESS / "coreproxy_words.rs").read_text(encoding="utf-8")
        for target in row.forwards.values():
            forward = getattr(self.words, target.rpartition(".")[2])
            self.assertIn('"%s"' % forward.case, rust, target)
        platform = (HARNESS / "coreproxy_platform.rs").read_text(encoding="utf-8")
        self.assertIn('"words" => crate::coreproxy_words::batch(&cases)', platform)
        self.assertIn("pub mod coreproxy_words;", (HARNESS / "lib.rs").read_text(encoding="utf-8"))

    def test_each_forward_keeps_the_reference_s_signature(self):
        for name in self.words.L10N:
            reference = getattr(self.l10n, name)
            reference = getattr(reference, "__wrapped__", reference)
            self.assertEqual(list(inspect.signature(self._installed(name)).parameters),
                             list(inspect.signature(reference).parameters), name)

    def test_a_test_s_own_catalogs_are_refused(self):
        text = self._installed("text")
        directory = self.l10n.DIRECTORY
        self.l10n.DIRECTORY = Path("C:/car-no-catalogs")
        try:
            with self.assertRaises(self.package.Refused):
                text("menu.quit", "en")
        finally:
            self.l10n.DIRECTORY = directory
        self.l10n._CACHE["en"] = {"menu.quit": "x"}
        try:
            with self.assertRaises(self.package.Refused):
                self._installed("catalog")("en")
        finally:
            self.l10n._CACHE.pop("en", None)
        self.assertEqual(self.sent, [])

    def test_what_json_cannot_carry_is_refused_never_converted(self):
        with self.assertRaises(self.package.Refused):
            self._installed("text")(3, "en")
        with self.assertRaises(self.package.Refused):
            self._installed("preferred_languages")({"LANG": 7})
        with self.assertRaises(self.package.Refused):
            self._installed("right_to_left")(["ar"])
        self.assertEqual(self.sent, [])

    def test_each_function_asks_the_module_s_own_functions_as_the_reference_does(self):
        """A test's patch of `preferred_languages`, `from_system` or `_windows_preferred` is what the forwards ask, and
        only where the reference's body would ask it."""
        asked = []
        for name in ("_windows_preferred", "preferred_languages", "from_system", "resolve"):
            self.addCleanup(setattr, self.l10n, name, getattr(self.l10n, name))
        self.l10n._windows_preferred = lambda: asked.append("windows") or ["ko-KR"]
        self._installed("preferred_languages")({"CODEX_AUTO_RESUME_LANG": "ja"})
        self.assertEqual(asked, [])
        self.assertEqual(self.sent[-1][1]["args"], [{"CODEX_AUTO_RESUME_LANG": "ja"}, []])
        self._installed("preferred_languages")({})
        self.assertEqual((asked, self.sent[-1][1]["args"]), (["windows"], [{}, ["ko-KR"]]))
        self.l10n.preferred_languages = lambda environ=None: asked.append("preferred") or ["sv-SE", "ko-KR"]
        self._installed("from_system")()
        self.assertEqual((asked[-1], self.sent[-1][1]["args"]), ("preferred", [{}, ["sv-SE", "ko-KR"]]))
        self.l10n.from_system = lambda environ=None: asked.append("system") or "de"
        self.assertEqual(self._installed("resolve")("system"), "de")
        self.assertEqual(asked[-1], "system")
        sent = len(self.sent)
        self._installed("resolve")("fr", {})
        self.assertEqual((len(self.sent), self.sent[-1][1]["args"], asked[-1]), (sent + 1, ["fr", {}, []], "system"))
        self.l10n.resolve = lambda preference, environ=None: asked.append(("resolve", preference)) or "it"
        self.assertEqual(self._installed("current")(), "it")
        self.assertEqual(asked[-1], ("resolve", self.l10n._preference))

def _control():
    _package()
    return importlib.import_module("rustdiff_coreproxy.control")


def _forwarded():
    """Every name this seat's forwards answer and its fault switch names (CAR_COREPROXY_FAULT)."""
    return tuple(_words().FORWARDED) + tuple(_control().FORWARDED)


class ControlTableTests(unittest.TestCase):
    def setUp(self):
        self.table = _load("rustdiff_coreproxy_table", PROXY / "table.py")
        self.rows = {module: row for module, row in self.table.MODULES.items()
                     if row.seat == SEAT and "control.Mixin" in row.forwards.values()}
        self.control = _control()

    def test_the_seat_has_a_row_for_every_mixin_it_forwards(self):
        self.assertEqual(sorted(self.rows), sorted(self.control.MIXINS))
        for module, row in self.rows.items():
            mixin, _ = self.control.MIXINS[module]
            self.assertEqual(row.forwards, {mixin: "control.Mixin"}, module)

    def test_every_forwarded_method_is_the_reference_mixin_s_own(self):
        for module, (mixin, methods) in self.control.MIXINS.items():
            reference = getattr(importlib.import_module(module), mixin)
            while "__coreproxy__" in vars(reference):      # under the proxy: the reference beneath
                reference = reference.__mro__[1]
            for name in methods:
                self.assertIn(name, vars(reference), "%s.%s" % (mixin, name))
                self.assertTrue(callable(getattr(reference, name)), name)

    def test_every_forwarded_method_has_an_arm_in_the_rust_side(self):
        rust = (HARNESS / "coreproxy_control.rs").read_text(encoding="utf-8")
        arms = set(re.findall(r'^\s*"([a-z_]+)"(?:\s*\|\s*"[a-z_]+")*\s*=>', rust, re.M))
        arms |= set(re.findall(r'\|\s*"([a-z_]+)"\s*=>', rust))
        self.assertGreater(len(self.control.FORWARDED), 30)
        for name in self.control.FORWARDED:
            self.assertIn(name.split(".", 1)[1], arms, name)

    def test_the_area_is_served_registered_and_has_its_fault_switch(self):
        lib = (HARNESS / "lib.rs").read_text(encoding="utf-8")
        self.assertIn("pub mod coreproxy_control;", lib)
        self.assertIn('Some(("control", op)) => coreproxy_control::answer(op, request)', lib)
        self.assertEqual(self.table.AREAS["control"], "coreproxy_control.rs")
        self.assertIn("faulted(&name)", (HARNESS / "coreproxy_control.rs").read_text(encoding="utf-8"))
        ledger = _load("rustdiff_coreproxy_ledger", PROXY / "ledger.py")
        self.assertIn("coreproxy.control.call", ledger.NAMED_CALLS)
        self.assertEqual(ledger.fault_name("coreproxy.control.call control.set_enabled"), "control.set_enabled")

    def test_what_waits_is_the_reference_s_and_not_forwarded(self):
        for module, row in self.rows.items():
            _, methods = self.control.MIXINS[module]
            for name in row.waits:
                self.assertNotIn(name.split(".")[-1], methods, name)




class LedgerTests(unittest.TestCase):
    def setUp(self):
        self.ledger = _load("rustdiff_coreproxy_ledger", PROXY / "ledger.py")
        self.own = _load("rustdiff_coreproxy_watch_ledger", PROXY / "watch_ledger.py")
        self.rows = [row for row in self.ledger.read_ledger() if SEAT in row["seat"].split(",")]

    def test_the_seat_has_rows_and_every_difference_of_a_file_it_holds_is_explained(self):
        self.assertTrue(self.rows)
        for row in self.rows:
            explained = [key for key in self.own.DIFFERS if key.split(".")[0] == row["file"][:-3]]
            everyone = [key for key in self.ledger.DIFFERS if key.split(".")[0] == row["file"][:-3]]
            self.assertLessEqual(set(explained), set(everyone), row)
            self.assertEqual(row["differ"], len(everyone), row)

    def test_every_difference_is_a_limit_of_the_proxy_or_a_real_difference_with_its_reason(self):
        files = {row["file"] for row in self.ledger.read_ledger()}
        for key, (kind, reason) in self.own.DIFFERS.items():
            self.assertIn(kind, ("limit", "differ"), key)
            self.assertGreater(len(reason), 30, key)
            self.assertIn(key.split(".")[0] + ".py", files, key)

    def test_every_kill_names_a_forwarded_method_and_a_test_of_a_ledger_file(self):
        files = {row["file"][:-3] for row in self.ledger.read_ledger()}
        forwarded = set(_forwarded())
        self.assertGreaterEqual(len(self.own.KILLS), 5)
        for name, killed in self.own.KILLS.items():
            self.assertIn(name, forwarded, name)
            self.assertTrue(killed, name)
            for test in killed:
                self.assertIn(test.split(".")[0], files, (name, test))


class _Plug:
    null = False


class ControlForwarderTests(unittest.TestCase):
    """The forwarders' refusals, asked before anything is sent: a refusal never reaches the pipe."""

    def setUp(self):
        self.control = _control()
        self.package = sys.modules["rustdiff_coreproxy"]
        sent = []
        self.sent = sent
        original = self.package.PIPE.request
        self.package.PIPE.request = lambda *args, **kwargs: sent.append((args, kwargs)) or None
        self.addCleanup(setattr, self.package.PIPE, "request", original)

    def _installed(self, module, name):
        mixin, _ = self.control.MIXINS[module]
        reference = getattr(importlib.import_module(module), mixin)
        while "__coreproxy__" in vars(reference):      # under the proxy: the reference beneath
            reference = reference.__mro__[1]
        installed = self.control.Mixin.__coreproxy_install__(reference)
        self.assertTrue(issubclass(installed, reference))
        self.assertEqual(installed.__name__, reference.__name__)
        return installed

    def _object(self, installed, plug):
        config = importlib.import_module("codex_auto_resume.config")
        held = types.SimpleNamespace(plug=plug, paths=config.Paths("C:/car-no-home"))
        return held

    def test_a_plug_of_the_edition_s_own_is_refused_where_the_reference_asks_it(self):
        installed = self._installed("codex_auto_resume.control.actions", "cancel_thread")
        with self.assertRaises(self.package.Refused):
            installed.cancel_thread(self._object(installed, _Plug()), "00000000-0000-7000-8000-000000000001")
        self.assertEqual(self.sent, [])

    def _forwarded_sources(self):
        for module, (mixin, methods) in self.control.MIXINS.items():
            reference = getattr(importlib.import_module(module), mixin)
            while "__coreproxy__" in vars(reference):
                reference = reference.__mro__[1]
            for name in methods:
                yield name, inspect.getsource(getattr(reference, name))

    def test_the_plug_the_watcher_and_the_wake_are_read_exactly_where_the_reference_reads_them(self):
        """PLUG_ASKED, WATCHED and WAKES are the forwarded methods whose reference body asks the plug, lists through
        `_described` (which asks `self._watcher`) and signals the WakeEvent - no more, no fewer."""
        sources = dict(self._forwarded_sources())
        self.assertEqual(self.control.PLUG_ASKED, {name for name, body in sources.items() if "self.plug" in body})
        self.assertEqual(self.control.WATCHED, {name for name, body in sources.items() if "self._described(" in body})
        self.assertEqual(self.control.WAKES, {name for name, body in sources.items() if "WakeEvent(" in body})

    def test_a_source_of_the_test_s_own_and_a_history_other_than_the_default_are_refused(self):
        installed = self._installed("codex_auto_resume.control.records", "history")
        held = self._object(installed, types.SimpleNamespace(null=True))
        with self.assertRaises(self.package.Refused):
            installed.list_pending(held, False, object())
        with self.assertRaises(self.package.Refused):
            installed.history(held, 10)
        with self.assertRaises(self.package.Refused):
            installed.history(held, include_hidden=True)
        self.assertEqual(self.sent, [])

    def test_a_now_that_is_not_a_number_is_refused_never_converted(self):
        installed = self._installed("codex_auto_resume.control.poweraction", "power_refused")
        held = self._object(installed, types.SimpleNamespace(null=True))
        for now in ("12.5", True, [1]):
            with self.assertRaises(self.package.Refused):
                installed.power_refused(held, now)
        self.assertEqual(self.sent, [])

    def test_a_call_the_reference_would_refuse_raises_its_type_error(self):
        installed = self._installed("codex_auto_resume.control.actions", "set_enabled")
        held = self._object(installed, types.SimpleNamespace(null=True))
        with self.assertRaises(TypeError):
            installed.set_enabled(held)
        with self.assertRaises(TypeError):
            installed.cancel_interruption(held, "x", "positional actor")
        self.assertEqual(self.sent, [])

    def test_each_forward_keeps_the_reference_s_signature(self):
        for module, (mixin, methods) in self.control.MIXINS.items():
            installed = self._installed(module, mixin)
            reference = installed.__mro__[1]
            for name in methods:
                self.assertEqual(inspect.signature(getattr(installed, name)).parameters.keys(),
                                 inspect.signature(getattr(reference, name)).parameters.keys(), name)


if __name__ == "__main__":
    unittest.main()
