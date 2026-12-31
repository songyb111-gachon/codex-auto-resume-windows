"""v0.6.11: the edition beside the version - since v0.6.14 an advanced edition's only.

The maintainer's rule: wherever the version is shown, the edition is named beside it - the Dashboard's save
bar ("v0.6.11 · Standard"), Diagnostics' Version row, the panel's heading in Codex - and the
notification-area icon's tooltip names it after the product. Positions and every other word stay.
The maintainer's rule of 2026-10-05, from v0.6.14: no Standard label in the standard edition - each of those
surfaces shows the version (or the product's name) alone there, exactly as with no edition at all, while
an advanced installation, loaded or not, keeps its word. Only the word goes: the status still carries the
code `standard`, and the version picker's Edition column still says Standard, since there it names what a
row installs (test_gui_versions).

One code says which (edition.shown): `standard` or `advanced`, the edition that runs, or
`advanced_not_loaded` for an advanced installation whose package could not be taken - it runs as the
standard edition, and says so. The status carries it for the window and the panel, the watcher hands
it to its icon, and each surface says it in the catalog's word for the reader's language
(`edition.<code>`, in all 18 catalogs).
"""
from __future__ import annotations

from scripts.build import ref26
import json
from pathlib import Path
import re
import sys
import unittest

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

from codex_auto_resume import brand, control, edition, interface, l10n  # noqa: E402
from codex_auto_resume.domain.plug import NULL, DamagedPlug, Edition, Plug, PlugFailure, guard  # noqa: E402
from codex_auto_resume.mcp import panel  # noqa: E402
from codex_auto_resume.ui import tray  # noqa: E402
from test_control import ControlTestCase  # noqa: E402
from test_mcpui_v063 import ROOT_TOKENS, RULES, declared  # noqa: E402
from test_mcpui_v064 import NODE, run_page, say, snapshot  # noqa: E402



ROOT = Path(__file__).resolve().parents[1]
CODES = ("standard", "advanced", edition.NOT_LOADED)
# The codes whose word a surface shows beside the version (v0.6.14): an advanced installation's, loaded or not.
NAMED = ("advanced", edition.NOT_LOADED)
CRATES = ROOT / "src/rust/crates"


class AdvancedPlug(Plug):
    """An advanced edition's plug that answers nothing: only its edition is asked here."""
    __slots__ = ()
    edition = Edition.ADVANCED
    badge = "Advanced"


class ShownTests(unittest.TestCase):
    def test_the_code_is_the_edition_that_runs(self):
        self.assertEqual(edition.shown(NULL), "standard")
        self.assertEqual(edition.shown(guard(NULL)), "standard")
        self.assertEqual(edition.shown(AdvancedPlug()), "advanced")
        self.assertEqual(edition.shown(guard(AdvancedPlug())), "advanced")
        for failure in PlugFailure:
            with self.subTest(failure):
                self.assertEqual(edition.shown(DamagedPlug(failure)), "advanced_not_loaded")
                self.assertEqual(edition.shown(guard(DamagedPlug(failure))), "advanced_not_loaded")
        self.assertEqual(edition.NOT_LOADED, "advanced_not_loaded")
        self.assertEqual(set(CODES), {str(item) for item in Edition} | {edition.NOT_LOADED})

    def test_every_catalog_says_each_in_a_word_of_its_own(self):
        for locale in l10n.LOCALES:
            table = l10n._read(locale)
            with self.subTest(locale):
                words = [table["edition." + code] for code in CODES]
                self.assertTrue(all(word.strip() for word in words))
                self.assertEqual(len(set(words)), len(words), words)
                self.assertFalse(any(l10n.placeholders(word) for word in words))
                # Not loaded is the advanced edition's word, and says more.
                self.assertTrue(words[2].startswith(words[1]), words)
        english = l10n._read(l10n.DEFAULT)
        self.assertEqual([english["edition." + code] for code in CODES],
                         ["Standard", "Advanced", "Advanced - not loaded"])


class StatusTests(ControlTestCase):
    def test_the_status_names_the_edition_after_the_version(self):
        status = self.control.get_status()
        self.assertEqual(status["edition"], "standard")
        self.assertEqual(list(status)[:2], ["version", "edition"])

    def test_an_advanced_plug_is_named_and_one_not_loaded_says_so(self):
        advanced = control.Control(self.paths, plug=AdvancedPlug())
        self.assertEqual(advanced.get_status()["edition"], "advanced")
        damaged = control.Control(self.paths, plug=DamagedPlug(PlugFailure.IMPORT_FAILED))
        self.assertEqual(damaged.get_status()["edition"], "advanced_not_loaded")


class TooltipTests(unittest.TestCase):
    def test_the_title_names_the_edition_in_the_readers_word(self):
        english, korean = interface.STRINGS["en"], interface.STRINGS["ko"]
        paused = {"enabled": False}
        self.assertEqual(tray.tooltip(paused, english, 0, "advanced"), "Codex Auto Resume · Advanced\nPaused")
        self.assertEqual(tray.tooltip(paused, korean, 0, "advanced"),
                         "Codex Auto Resume · 고급판\n" + korean["tray.paused"])
        self.assertEqual(tray.tooltip(paused, english, 0, edition.NOT_LOADED),
                         "Codex Auto Resume · Advanced - not loaded\nPaused")
        self.assertEqual(tray.tooltip({}, english, 0, "advanced"), "Codex Auto Resume · Advanced")
        # With no edition handed to it, the tooltip is what it was - and since v0.6.14 so is the standard edition's,
        # whose word is named in no language's title.
        self.assertEqual(tray.tooltip(paused, english, 0), "Codex Auto Resume\nPaused")
        self.assertEqual(tray.tooltip(paused, english, 0, "standard"), "Codex Auto Resume\nPaused")
        self.assertEqual(tray.tooltip(paused, korean, 0, "standard"), "Codex Auto Resume\n" + korean["tray.paused"])

    def test_the_standard_edition_is_named_nowhere_in_the_tooltip(self):
        """v0.6.14 (the maintainer, 2026-10-05): the standard edition's tooltip is the one with no edition, in every
        language and every state - its catalog word appears nowhere in its title - while the code it is handed
        stays the status's."""
        self.assertEqual(tray.UNNAMED_EDITION, str(Edition.STANDARD))
        self.assertEqual(edition.shown(NULL), tray.UNNAMED_EDITION)
        english = interface.STRINGS["en"]
        self.assertEqual(tray.tooltip({"enabled": False}, english, 0, "standard"), "Codex Auto Resume\nPaused")
        self.assertEqual(tray.tooltip({}, english, 0, "standard"), "Codex Auto Resume")
        snapshots = ({}, {"enabled": False}, {"failed": True}, {"enabled": True},
                     {"enabled": True, "waiting": 2, "running": 1, "next_at": 200})
        for language, strings in interface.STRINGS.items():
            word = strings["edition.standard"]
            for state in snapshots:
                with self.subTest(language=language, snapshot=state):
                    text = tray.tooltip(state, strings, 0, "standard")
                    self.assertEqual(text, tray.tooltip(state, strings, 0))
                    self.assertNotIn(word, text.split("\n", 1)[0])
                    self.assertNotIn(" · " + word, text)

    def test_every_language_keeps_its_whole_tooltip_with_the_longest_edition(self):
        for language, strings in interface.STRINGS.items():
            for code in CODES:
                with self.subTest(language=language, edition=code):
                    busy = {"enabled": True, "waiting": 99, "running": 99, "next_at": 10 ** 6}
                    text = tray.tooltip(busy, strings, 0, code)
                    self.assertLess(len(text), tray.TIP_CHARS)
                    # Nothing cut: the status line is the one the tooltip without the edition ends in.
                    self.assertTrue(text.endswith(tray.tooltip(busy, strings, 0).split("\n", 1)[1]))

    def test_the_watcher_hands_its_icon_the_edition_that_runs(self):
        app = (ref26.source("src/codex_auto_resume") / "runtime" / "app.py").read_text(encoding="utf-8")
        self.assertIn("edition=edition.shown(self.plug)", app)
        icon = (ref26.source("src/codex_auto_resume") / "ui" / "tray" / "icon.py").read_text(encoding="utf-8")
        # v0.6.24: and every tooltip_parts call, which the icon's own card is drawn from - each hands the edition.
        self.assertEqual(icon.count("tooltip(") + icon.count("tooltip_parts("), icon.count("time.time(), self.edition)"))
        self.assertEqual(icon.count("tooltip_parts("), 1)


class PanelTests(unittest.TestCase):
    def test_the_heading_names_the_edition_beside_the_version(self):
        # v0.6.24 (the maintainer, 2026-11-19, "버전 표시에 v 빼고 버전 숫자만 넣자"): the version's number alone, no "v".
        script = (ROOT / "src" / "codex_auto_resume" / "mcp" / "assets" / "panel.js").read_text(encoding="utf-8")
        heading = script[script.index("function renderHero("):]
        heading = heading[:heading.index("var line = ")]
        self.assertIn("'Codex Auto Resume · ' + (status.version || '?')", heading)
        # v0.6.14: an advanced edition's word only - the standard edition is named nowhere beside the version.
        self.assertIn("var named = status.edition && status.edition !== '%s';" % tray.UNNAMED_EDITION, heading)
        self.assertIn("if (named) eyebrow.appendChild(element('span', 'edition', "
                      "t('edition.' + status.edition, status.edition)));", heading)
        _names, prefixes = panel.panel_keys()
        self.assertIn("edition.", prefixes)
        for locale, table in panel.panel_catalogs().items():
            with self.subTest(locale):
                for code in CODES:
                    self.assertIn("edition." + code, table)

    @unittest.skipUnless(NODE, "needs Node to run the panel's own code")
    def test_the_edition_follows_the_version_after_a_space_with_no_separator(self):
        """The maintainer's decision of 2026-10-02: quiet secondary text after the version, not "· Advanced"."""
        for code in NAMED:
            data = snapshot(interface_language="ko")
            data["status"].update(version="0.6.11-beta.2", edition=code)
            shown = run_page(say("""(function () {
              var eyebrow = ROOT_NODE.all(function (n) { return n.className === 'eyebrow'; })[0];
              return {text: eyebrow.textContent, own: eyebrow._text,
                      spans: eyebrow.children.map(function (n) { return [n.tagName, n.className, n.textContent]; })};
            })()"""), data=data, locale="ko")
            word = l10n._read("ko")["edition." + code]
            with self.subTest(code):
                self.assertEqual(shown["own"], "Codex Auto Resume · 0.6.11-beta.2 ")
                self.assertEqual(shown["spans"], [["span", "edition", word]])
                self.assertEqual(shown["text"], "Codex Auto Resume · 0.6.11-beta.2 " + word)
        # A status that names no edition shows the version alone, as before - and since v0.6.14 so does one that
        # names the standard edition: no space after the version, nothing after it.
        shown = run_page(say("ROOT_NODE.all(function (n) { return n.className === 'eyebrow'; })"
                             ".map(function (n) { return [n.textContent, n.children.length]; })"))
        self.assertEqual(shown, [["Codex Auto Resume · 0", 0]])
        data = snapshot(interface_language="ko")
        data["status"].update(version="0.6.11-beta.2", edition="standard")
        shown = run_page(say("ROOT_NODE.all(function (n) { return n.className === 'eyebrow'; })"
                             ".map(function (n) { return [n.textContent, n._text, n.children.length]; })"),
                         data=data, locale="ko")
        self.assertEqual(shown, [["Codex Auto Resume · 0.6.11-beta.2", "Codex Auto Resume · 0.6.11-beta.2", 0]])

    @unittest.skipUnless(NODE, "needs Node to run the panel's own code")
    def test_the_standard_edition_is_named_nowhere_in_the_heading(self):
        """v0.6.14 (the maintainer, 2026-10-05): in every language the panel offers, the standard edition's heading is the
        version alone - no trailing space, no .edition span anywhere on the page, and not its catalog word."""
        for locale in l10n.OFFERED:
            data = snapshot(interface_language=locale)
            data["status"].update(version="0.6.14", edition="standard")
            shown = run_page(say("""(function () {
              var eyebrow = ROOT_NODE.all(function (n) { return n.className === 'eyebrow'; })[0];
              return {text: eyebrow.textContent, own: eyebrow._text, children: eyebrow.children.length,
                      editions: ROOT_NODE.all(function (n) { return n.className === 'edition'; }).length};
            })()"""), data=data, locale=locale)
            with self.subTest(locale):
                self.assertEqual(shown, {"text": "Codex Auto Resume · 0.6.14", "own": "Codex Auto Resume · 0.6.14",
                                         "children": 0, "editions": 0})
                self.assertNotIn(l10n._read(locale)["edition.standard"], shown["text"])

    def test_the_edition_is_smaller_muted_and_on_the_versions_baseline(self):
        """Smaller - .5625 of the eyebrow, never under 9px - muted in both editions (nothing names one edition's
        colour), and on the version's baseline - which an inline run in the eyebrow's line is, and nothing moves it
        off."""
        self.assertEqual(declared(".edition", "font-size"), "var(--type-edition)")
        self.assertEqual(ROOT_TOKENS["--type-edition"], "max(9px, calc(var(--type-small) * .5625))")
        self.assertEqual(declared(".edition", "color"), "var(--muted)")
        self.assertEqual(declared(".edition", "vertical-align"), "baseline")
        self.assertEqual(declared(".eyebrow", "color"), "var(--muted)")
        small = brand.TYPE_SCALE["small"]
        self.assertLess(max(9, small * .5625), small)
        for _where, selectors, declarations in RULES:
            if any("edition" in selector for selector in selectors):
                self.assertEqual(selectors, (".edition",), "one rule, for every edition")
                self.assertNotIn("display", declarations)
                self.assertNotIn("position", declarations)

    def test_the_panel_and_the_window_take_the_same_two_numbers(self):
        theme = (CRATES / "car-ui/src/theme.rs").read_text(encoding="utf-8")
        self.assertIn("version.min((version * 0.5625).max(9.0 * text.factor()))", theme)
        self.assertEqual(ROOT_TOKENS["--type-edition"], "max(9px, calc(var(--type-small) * .5625))")


class WindowTests(unittest.TestCase):
    def test_the_save_bar_and_diagnostics_show_the_version_line(self):
        hero = (CRATES / "car-window/src/hero.rs").read_text(encoding="utf-8")
        health = (CRATES / "car-window/src/diagnostics/health.rs").read_text(encoding="utf-8")
        self.assertIn('version: release(status.version().and_then(Str::as_str).unwrap_or("")).into()', hero)
        self.assertIn(".split_once('-')", hero)
        self.assertIn('.filter(|s| !s.is_empty() && *s != "standard")', hero)
        self.assertIn('*version = format!("v{}", text(status, "version").unwrap_or_default());', health)
        self.assertIn('.filter(|name| !matches!(*name, "" | "standard"))', health)
        self.assertIn("fact.write_beside(v, line, model.edition.as_deref())", health)
        beside = (CRATES / "car-ui/src/tree/label/beside.rs").read_text(encoding="utf-8")
        self.assertIn('format!("{number} {word}")', beside)
        self.assertIn("painter.text(&word, second, with.skin.colour(Token::Secondary))", beside)
        self.assertNotIn("Token::Accent", beside)

    def test_the_layout_audit_measures_the_longest_edition(self):
        from test_gui_layout import fullest_snapshot
        self.assertEqual(fullest_snapshot(0)["status"]["edition"], edition.NOT_LOADED)
        longest = {locale: max((l10n._read(locale)["edition." + code] for code in CODES), key=len)
                   for locale in l10n.LOCALES}
        for locale, word in longest.items():
            with self.subTest(locale):
                self.assertEqual(word, l10n._read(locale)["edition." + edition.NOT_LOADED])


# QuietEditionTests now draw into memory in car-ui/src/tree/label/beside_tests.rs.
# The displayed and accessible version lines are checked together by
# car-window/src/diagnostics/tests.rs::only_an_advanced_edition_is_named.

if __name__ == "__main__":
    unittest.main()
