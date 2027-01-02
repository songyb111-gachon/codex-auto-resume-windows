"""The Advanced features pictures name this checkout's version and speak in its words (tests/test_pictures_say_today is the
standard pages').

The code that answers the pictured window is the published v0.6.26's, whose own catalogs lie beside it. These ask the
files of this checkout.
"""
from __future__ import annotations

import json
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts" / "build"))

import advanced_shots  # noqa: E402

advanced_shots.advanced_path()

CATALOGS = ROOT / "src" / "advanced" / "src" / "codex_auto_resume_advanced" / "locales"
VERSION = json.loads((ROOT / ".codex-plugin" / "plugin.json").read_text(encoding="utf-8"))["version"]
FIELDS = ("does", "departs", "risks", "stop", "instead")


class AdvancedPicturesSayTodayTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.said = {locale: advanced_shots.read_answers("advanced", "base", locale)[0] for locale in advanced_shots.LOCALES}
        cls.words = {locale: json.loads((CATALOGS / (locale + ".json")).read_text(encoding="utf-8"))
                     for locale in advanced_shots.LOCALES}

    def replies(self, locale, command):
        return [(argument, reply) for asked, argument, reply in self.said[locale] if asked == command]

    def test_the_page_is_given_this_checkouts_words(self):
        for locale, words in self.words.items():
            with self.subTest(locale):
                (_argument, reply), = self.replies(locale, "advanced-words")
                given = reply["result"]["words"]
                self.assertEqual(given, {key: words[key] for key in given})
                # And none of the page's own is held back: the window would show what it was built with.
                self.assertEqual([key for key in words if key.startswith("page.") and key not in given], [])

    def test_every_statement_is_this_checkouts(self):
        for locale, words in self.words.items():
            statements = self.replies(locale, "advanced-statement")
            self.assertGreater(len(statements), 40)
            for argument, reply in statements:
                with self.subTest(locale=locale, capability=argument["capability"]):
                    told = json.dumps(reply["result"]["fields"], ensure_ascii=False)
                    for field in FIELDS:
                        said = words["statement.%s.%s" % (argument["capability"], field)]
                        self.assertIn(json.dumps(said, ensure_ascii=False)[1:-1], told)

    def test_the_window_is_told_this_checkouts_version(self):
        for locale in self.words:
            with self.subTest(locale):
                (_argument, reply), = self.replies(locale, "status")
                self.assertEqual(reply["status"]["version"], VERSION)
                self.assertEqual(reply["status"]["watcher"]["code_version"], VERSION)


if __name__ == "__main__":
    unittest.main()
