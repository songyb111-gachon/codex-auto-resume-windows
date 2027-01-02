"""The shipped card uses the bridge vocabulary and the same translated words in both cores."""

import ast
import json
from pathlib import Path
import re
import sys
import unittest

import current_words

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))
from codex_auto_resume import controlcli, l10n, poweraction  # noqa: E402
from codex_auto_resume.domain.power_vocabulary import (  # noqa: E402
    PowerAction, PowerAfter, PowerRepeat, PowerUnavailable, PowerWait,
)

CRATES = ROOT / "src/rust/crates"
WINDOW = CRATES / "car-window/src"


class VocabularyTests(unittest.TestCase):
    def setUp(self):
        self.card = (WINDOW / "settings/power.rs").read_text(encoding="utf-8")

    def test_the_choices_are_the_bridges_and_only_those_four_are_sent(self):
        for name, choices in (("ACTIONS", PowerAction), ("AFTER", PowerAfter), ("REPEAT", PowerRepeat),
                              ("GRACE", poweraction.GRACE_MINUTES)):
            values = re.search(r"const " + name + r": \[&str; \d+\] = (\[[^]]+\]);", self.card)
            self.assertEqual(ast.literal_eval(values[1]), [str(v) for v in choices])
        self.assertIn('["", "all_recovered", "once", "5"]', self.card)
        arm = self.card.split("let [action, after, repeat, grace]", 1)[1].split("let accept", 1)[0]
        self.assertEqual(tuple(re.findall(r'\("(\w+)", ', arm)), poweraction.CHOICE_KEYS)
        data = (WINDOW / "data.rs").read_text(encoding="utf-8")
        for command in ("power-action", "power-arm", "power-disarm"):
            self.assertIn(command, controlcli.PLAIN + controlcli.WITH_ARGUMENT)
            self.assertIn('"' + command + '"', self.card + data)

    def test_only_visible_general_requests_the_options_and_save_ignores_them(self):
        data = (WINDOW / "data.rs").read_text(encoding="utf-8")
        cards = data.split("fn cards(", 1)[1].split("\n    }", 1)[0]
        self.assertIn('if self.editors && self.page == "settings"', cards)
        self.assertIn('"general" => self.ask(Read::Power)', cards)
        self.assertEqual(data.count("self.ask(Read::Power)"), 1)
        save = (WINDOW / "settings/save.rs").read_text(encoding="utf-8")
        self.assertNotIn("self.power", save)
        self.assertIn("w.data.busy.waiting() || !self.can_switch()", self.card)
        self.assertIn("if self.reading || w.data.loading(Read::Power)", self.card)

    def test_every_bridge_reason_and_every_card_word_is_translated(self):
        english = current_words.read("en")
        keys = {key for key in english if key.startswith("power.")}
        self.assertGreaterEqual(len(keys), 50)
        for reason in PowerUnavailable:
            self.assertIn('"' + str(reason) + '"', self.card)
        self.assertIn('format!("power.wait.{key}")', self.card)
        self.assertIn('format!("power.last.{k}")', self.card)
        for reason in PowerWait:
            self.assertIn("power.wait." + str(reason), keys)
        for result in ("failed", "skipped", "not_met", "stale", "lapsed", "unavailable"):
            self.assertIn('"' + result + '"', self.card)
            self.assertIn("power.last." + result, keys)
        for group, choices in (("action", PowerAction), ("after", PowerAfter), ("repeat", PowerRepeat),
                               ("state.grace", PowerAction), ("state.on", PowerAction),
                               ("state.tasks", PowerAction), ("last.done", PowerAction)):
            for choice in choices:
                self.assertIn("power." + group + "." + str(choice), keys)
        for template in ("power.state.grace.{action}", "power.state.{what}.{action}",
                         "power.state.off", "power.last.done.{}", "power.action", "power.after", "power.repeat"):
            self.assertIn('"' + template + '"', self.card)
        for key in keys:
            if not key.startswith(("power.wait.", "power.last.", "power.state.", "power.action.",
                                   "power.after.", "power.repeat.")):
                self.assertIn('"' + key + '"', self.card)
        for locale in l10n.LOCALES:
            table = current_words.read(locale)
            path = CRATES / "car-words/locales" / (locale + ".json")
            shipped = json.loads(path.read_text(encoding="utf-8"))
            for key in keys | {"time.minutes", "action.cancel"}:
                with self.subTest(locale=locale, key=key):
                    self.assertTrue(table[key])
                    self.assertEqual(shipped[key], table[key])
            for key in ("power.turn_on", "power.turn_off"):
                self.assertNotIn(key, table)
                self.assertNotIn(key, shipped)
