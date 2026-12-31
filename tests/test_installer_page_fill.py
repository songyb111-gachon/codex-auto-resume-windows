"""Every step the Rust installer lists must have words in every shipped catalog."""
import json
import unittest

import current_words

from codex_auto_resume import l10n
from setup_native import CRATES

STATE = {"done": "installer.progress.done", "now": "installer.progress.now", "todo": "installer.progress.todo"}


class PageFillTests(unittest.TestCase):
    def test_every_listed_step_has_its_words_in_every_catalog(self):
        table = (CRATES / "car-installer" / "tests" / "steps.txt").read_text(encoding="utf-8")
        pairs = [line.removeprefix("installer.steps.").split("=", 1)
                 for line in table.splitlines() if line.startswith("installer.steps.")]
        expected = ("ask check codex codex_wait dashboard download files finishing plugin "
                    "prepare remove_files remove_plugin setup unpack unregister verify watcher").split()
        self.assertCountEqual(expected, [key for key, _ in pairs])
        english = current_words.read("en")
        for key, text in pairs:
            self.assertEqual(english["installer.steps." + key], text)
        for locale in l10n.LOCALES:
            own = json.loads((current_words.DIRECTORY / ("%s.json" % locale)).read_text(encoding="utf-8"))
            with self.subTest(locale=locale):
                self.assertEqual([key for key, _ in pairs if "installer.steps." + key not in own], [])
                self.assertEqual([key for key in STATE.values() if key not in own], [])
