"""Literal word keys in the edition window resolve in the catalog it asks."""
from __future__ import annotations

import json
from pathlib import Path
import re
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

from advancedcase import ROOT  # noqa: E402
from codex_auto_resume import l10n  # noqa: E402
from codex_auto_resume_advanced import images  # noqa: E402

WINDOW = ROOT / "src/advanced/rust/crates/car-adv-window/src"
CATALOGS = ROOT / "src/advanced/src/codex_auto_resume_advanced/locales"
SOURCES = sorted(WINDOW.rglob("*.rs"))
WORD = re.compile(r'\.(?:w|fill)\(\s*"([^"]+)"(\s*\+)?')
SAID = re.compile(r'\.s\(\s*"([^"]+)"(\s*\+)?')


def words(locale):
    """This tree's own words: the window was written after v0.6.26's."""
    return json.loads((CATALOGS / f"{locale}.json").read_text(encoding="utf-8"))


def keys(pattern, source):
    return [(match.group(1), source.count("\n", 0, match.start()) + 1) for match in pattern.finditer(source)
            if not match.group(2)]


class WordKeyTests(unittest.TestCase):
    def test_there_are_sources_to_read(self):
        self.assertGreater(len(SOURCES), 10)

    def test_every_word_key_of_every_advanced_window_source_is_in_the_catalog(self):
        """Fails with a key missing its `page.` prefix (the M15 mistake) or spelled wrong, in any source."""
        known = words("en")
        missing = []
        for path in SOURCES:
            for key, line in keys(WORD, path.read_text(encoding="utf-8")):
                if "page." + key not in known:
                    missing.append("%s:%d %s" % (path.name, line, key))
        self.assertEqual(missing, [])

    def test_every_core_word_key_of_every_advanced_window_source_is_in_core(self):
        core = l10n.catalog("en")
        missing = []
        for path in SOURCES:
            for key, line in keys(SAID, path.read_text(encoding="utf-8")):
                if key not in core:
                    missing.append("%s:%d %s" % (path.name, line, key))
        self.assertEqual(missing, [])

    def test_the_chat_says_turn_it_on_first_by_its_page_key_in_every_language(self):
        source = (WINDOW / "chat.rs").read_text(encoding="utf-8")
        self.assertIn('c.w("refused.not_on")', source)
        self.assertIn('self.word(&format!("page.{key}"))', (WINDOW / "model.rs").read_text(encoding="utf-8"))
        for locale in l10n.LOCALES:
            with self.subTest(locale):
                self.assertTrue(words(locale).get("page.refused.not_on", "").strip())


class EditorCommentTests(unittest.TestCase):
    def test_the_editors_comment_gives_the_limits_the_images_module_holds(self):
        self.assertEqual((images.MOST_IMAGES, images.MOST_BYTES), (10, 20 * 1024 * 1024))
        source = (WINDOW / "editor.rs").read_text(encoding="utf-8")
        self.assertIn('self.images.len() >= self.limit("images")', source)
        self.assertIn('crate::pictures::problem(file, self.limit("image_bytes")', source)


if __name__ == "__main__":
    unittest.main()
