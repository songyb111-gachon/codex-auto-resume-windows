"""The pictures name this checkout's version and speak in its words.

The code that gathers their answers is the published v0.6.26's (scripts/build/ref26.py), and read by itself it takes the
manifest and the catalogs that lie beside it. A whole set of pictures was drawn that way once: every window in it named
v0.6.26 and used that version's words, and each digest in assets/screenshots.json agreed, since the tests asked the same
code. So these ask the files of this checkout instead.
"""
import json
from pathlib import Path
import re
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts" / "build"))

import make_screenshots as shots  # noqa: E402

PACKAGE = ROOT / "src" / "codex_auto_resume"
VERSION = json.loads((ROOT / ".codex-plugin" / "plugin.json").read_text(encoding="utf-8"))["version"]
PICTURED = tuple(shots.LOCALES + shots.EXTRA_LOCALES)


def words(locale: str) -> dict:
    """What this checkout ships: the locale's own words over the English ones."""
    found = {}
    for name in ("en", locale):
        found.update(json.loads((PACKAGE / "locales" / (name + ".json")).read_text(encoding="utf-8")))
    return found


def uncommented(text: str) -> list:
    """A panel file's lines without comments and blank lines."""
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    return [line.rstrip() for line in re.sub(r"(?m)^\s*//.*$", "", text).splitlines() if line.strip()]


class WindowTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.said = {locale: {line["command"]: line["reply"] for line in map(json.loads, text.splitlines())}
                    for locale, text in shots.window_envelopes(PICTURED).items()}

    def test_the_windows_are_given_this_checkouts_words(self):
        for locale in PICTURED:
            with self.subTest(locale):
                self.assertEqual(self.said[locale]["strings"]["strings"], words(locale))

    def test_the_windows_are_told_this_checkouts_version(self):
        for locale in PICTURED:
            with self.subTest(locale):
                status = self.said[locale]["status"]["status"]
                self.assertEqual(status["version"], VERSION)
                # The watcher that made the heartbeat is this version's too, or the window asks for a restart.
                self.assertEqual(status["watcher"]["code_version"], VERSION)


class DrawnTests(unittest.TestCase):
    def test_the_popup_and_the_card_use_this_checkouts_words(self):
        for locale in PICTURED:
            with self.subTest(locale):
                strings, _view = shots.popup_view(locale)
                self.assertEqual(strings, words(locale))
                self.assertEqual(shots.card_view(locale)["chip"], words(locale)["reason.usage_limit"])

    def test_the_moving_popup_and_the_icons_card_use_them_too(self):
        import motion_popup
        import motion_tip

        class Renderer:
            """Stands where the renderer does. The words are read before anything is drawn."""
            def __getattr__(self, name):
                raise StopIteration(name)

        class Render:
            def renderer(self):
                return Renderer()

        for made, more in ((motion_popup.PopupFrames, {}),
                           (motion_tip.TipFrames, {"work": (0, 0, 1, 1), "monitor": (0, 0, 1, 1), "box": (0, 0, 1, 1)})):
            with self.subTest(made.__name__):
                frames = made.__new__(made)
                try:
                    frames.__init__("ko", scale=2.0, render=Render(), **more)
                except StopIteration:
                    pass
                self.assertEqual(frames.strings, words("ko"))

    def test_the_panel_drawn_is_this_checkouts_but_for_comments(self):
        """Its page is put together by the published code. Were its files to move, the picture would stay behind."""
        from codex_auto_resume.mcp import panel
        published = Path(panel.__file__).parent / "assets"
        thumb = re.compile(r"::-webkit-scrollbar-thumb \{[^}]*\}")          # drawn as shipped (panel_html)
        for name in ("panel.js", "panel.css"):
            with self.subTest(name):
                was, now = (uncommented(thumb.sub("", (folder / name).read_text(encoding="utf-8")))
                            for folder in (published, PACKAGE / "mcp" / "assets"))
                self.assertEqual(now, was)


class ScopeTests(unittest.TestCase):
    def test_the_published_code_keeps_its_own_words_outside_a_picture(self):
        """Other tests of the same process compare it with what it was published with."""
        from codex_auto_resume import config, l10n
        before = config.version(), l10n.DIRECTORY, l10n.catalog("en")
        with shots.shipped():
            self.assertEqual(config.version(), VERSION)
            self.assertEqual(l10n.catalog("en"), words("en"))
            with shots.shipped():
                self.assertEqual(config.version(), VERSION)
            self.assertEqual(l10n.catalog("en"), words("en"))
        self.assertEqual((config.version(), l10n.DIRECTORY, l10n.catalog("en")), before)


if __name__ == "__main__":
    unittest.main()
