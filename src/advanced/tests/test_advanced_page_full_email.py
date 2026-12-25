"""Show full email addresses in both account cards (#74 follow-up, reported by @umeyir061; seat fullemail2).

The switch is account_auto_switch's option `full_email` (registry SWITCH: 1 on, 2 off), the one stored value. It is drawn
on that capability's column with its choices and - since seat fullemail2 - on account_switch's column too, wherever that
column shows the saved accounts (src/advanced/gui/AdvancedAccounts.cs BuildSharedFullEmail): the same switch, the same note,
and a press there sends the automatic switch's option, so the page read again draws the one value in both. Hidden where no
saved account is kept, in both. The window is driven as a person would (pagecase.PageCase); the listing is the real
bridge's with the option laid on as the Rust build lists it (the Python reference has no `full_email`).

GUI test module: compiles real executables, so it runs on its own.

    CODEX_AR_EDITION=advanced PYTHONPATH="src;src/advanced/src;tests" python -m unittest discover -s src/advanced/tests -p test_advanced_page_full_email.py
"""
from __future__ import annotations

import copy
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

from pagecase import CSC, POWERSHELL, PageCase, sent, snapshot  # noqa: E402

MANUAL = "account_switch"
AUTO = "account_auto_switch"
KEY = "full_email"
ON, OFF = 1, 2
NOTE = "Only this PC's Dashboard shows them. Reports and logs keep them masked."


def profile(key):
    return {"id": key, "mask": key + "@example.com", "plan": "plus", "state": "ready", "in_use": False}


def saved(*keys):
    return {"ok": True, "result": {"done": True, "refusal": None, "store": "usable", "offered": True, "add_state": None,
                                   "profiles": [profile(key) for key in keys]}}


def with_option(listing: dict, value: int) -> dict:
    """The real bridge's listing with account_auto_switch's Show full email addresses at `value`, as car-adv lists it."""
    listing = copy.deepcopy(listing)
    for item in listing["result"]["capabilities"]:
        if item["id"] == AUTO:
            item["options"] = [entry for entry in item.get("options") or [] if entry.get("key") != KEY]
            item["options"].append({"key": KEY, "choices": [ON, OFF], "value": value, "default": OFF})
            return listing
    raise AssertionError("the listing has no %s" % AUTO)


def switches(look) -> dict:
    return {each["key"]: each for each in look.get("switches") or []}


@unittest.skipUnless(CSC.is_file() and POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class PageTests(PageCase):
    @classmethod
    def scenario_both_cards(cls, bridge):
        """account_switch on, account_auto_switch never turned on, two saved accounts: account_switch's column shows the
        switch off; pressed, the automatic switch's option is sent; the page read again (the one value now on) draws it
        on in account_switch's column and in account_auto_switch's."""
        cls.watched(bridge, MANUAL, state="armed")
        script = cls.opening(bridge, "en")
        off = with_option(script["advanced-list"][0], OFF)
        on = with_option(script["advanced-list"][0], ON)
        script["advanced-list"] = [off]
        script["advanced-accounts"] = [saved("one", "two")] * 12
        steps = [{"do": "snapshot", "reply": snapshot()}, {"do": "show"}, {"do": "choose", "id": MANUAL}, {"do": "look"},
                 {"do": "reply", "key": "advanced-option", "with": [{"ok": True, "result": {"done": True, "generation": 9}}]},
                 {"do": "reply", "key": "advanced-list", "with": [on] * 6},
                 {"do": "set_option", "key": KEY, "value": ON}, {"do": "look"},
                 {"do": "choose", "id": AUTO}, {"do": "look"},
                 {"do": "choose", "id": MANUAL}, {"do": "look"}]
        return "en", {"script": script, "steps": steps}, {}

    @classmethod
    def scenario_none_kept(cls, bridge):
        """account_switch on, no saved account kept: no address it could show, so no switch on its column."""
        cls.watched(bridge, MANUAL, state="armed")
        script = cls.opening(bridge, "en")
        script["advanced-list"] = [with_option(script["advanced-list"][0], ON)]
        script["advanced-accounts"] = [saved()] * 6
        steps = [{"do": "snapshot", "reply": snapshot()}, {"do": "show"}, {"do": "choose", "id": MANUAL}, {"do": "look"},
                 {"do": "choose", "id": AUTO}, {"do": "look"}]
        return "en", {"script": script, "steps": steps}, {}

    def test_account_switch_shows_the_switch_and_its_note(self):
        """Fails without seat fullemail2: account_switch's column drew no Show full email addresses (#74)."""
        result, _ = self.of("scenario_both_cards")
        first = result["looks"][0]
        self.assertEqual(first["open"], MANUAL)
        self.assertIn(KEY, switches(first), first.get("switches"))
        self.assertFalse(switches(first)[KEY]["on"])
        self.assertTrue(switches(first)[KEY]["enabled"])
        self.assertEqual(switches(first)[KEY]["name"], "Show full email addresses")
        self.assertIn(NOTE, json.dumps(first, ensure_ascii=False))

    def test_a_press_there_sends_the_one_stored_value(self):
        """The press on account_switch's column writes account_auto_switch's option - never a second value."""
        result, _ = self.of("scenario_both_cards")
        options = sent(result, "advanced-option")
        self.assertEqual(len(options), 1, result["sent"])
        self.assertEqual((options[0]["capability"], options[0]["key"], options[0]["value"]), (AUTO, KEY, ON))

    def test_both_cards_then_read_it(self):
        result, _ = self.of("scenario_both_cards")
        after, auto, back = result["looks"][1:]
        self.assertEqual((after["open"], auto["open"], back["open"]), (MANUAL, AUTO, MANUAL))
        for look in (after, auto, back):
            with self.subTest(look["open"]):
                self.assertTrue(switches(look)[KEY]["on"], look.get("switches"))

    def test_hidden_where_no_saved_account_is_kept_in_both(self):
        result, _ = self.of("scenario_none_kept")
        for look in result["looks"]:
            with self.subTest(look["open"]):
                self.assertNotIn(KEY, switches(look), look.get("switches"))


if __name__ == "__main__":
    unittest.main()
