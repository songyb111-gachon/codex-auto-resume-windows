"""Native Dashboard appearance compared with Python's settings, palette and statistics contracts."""
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest

from codex_auto_resume import brand, settings
from codex_auto_resume.brand.tokens import EDITION_INK

ROOT = Path(__file__).resolve().parents[1]
RUST = ROOT / "src/rust"
CRATES = RUST / "crates"
UI = CRATES / "car-ui/src"
WINDOW = CRATES / "car-window/src"

TOKENS = {"Ink": "ink", "Muted": "muted", "Secondary": "muted", "Line": "line", "Surface": "surface",
          "Canvas": "canvas", "Raised": "raised", "Inset": "inset", "Accent": "accent",
          "AccentHover": "accent_hover", "AccentPressed": "accent_pressed", "OnAccent": "on_accent",
          "AccentSoft": "accent_soft", "Focus": "focus", "Active": "active", "Idle": "idle",
          "Attention": "attention", "Success": "success", "Waiting": "waiting", "Warning": "warning",
          "Danger": "danger", "Paused": "paused", "Card": None}
# And in High Contrast, the system colour.
SYSTEM = {"Ink": "WindowText", "Muted": "GrayText", "Secondary": "WindowText", "Line": "WindowFrame",
          "Surface": "Window", "Canvas": "Control", "Raised": "Window", "Inset": "Window", "Accent": "Highlight",
          "AccentHover": "Highlight", "AccentPressed": "Highlight", "OnAccent": "HighlightText",
          "AccentSoft": "Highlight", "Focus": "WindowText", "Active": "Highlight", "Idle": "GrayText",
          "Attention": "WindowText", "Success": "WindowText", "Waiting": "WindowText", "Warning": "WindowText",
          "Danger": "WindowText", "Paused": "GrayText", "Card": "Window"}

# name -> raw settings.json bytes, or None for no file at all. Each is an installation's config\settings.json,
# which the window must read exactly as settings.load reads it for the bridge.
STORED = {
    "missing": None,
    "dark": b'{"theme": "dark"}',
    "light": b'{"theme": "light", "interface_language": "ko"}',
    "system": b'{"theme": "system"}',
    "no_theme": b'{"interface_language": "ko"}',
    "other_case": b'{"theme": "Dark"}',
    "not_a_string": b'{"theme": 1}',
    "damaged": b'{"theme": "dark"',
    "not_an_object": b'["dark"]',
    "whitespace": b' \r\n\t{"theme": "light"}\r\n',
    "versioned": b'{"config_version": 3, "theme": "dark"}',
    # A byte order mark, as PowerShell 5.1's Set-Content -Encoding utf8 and older Notepad write one.
    "bom": b'\xef\xbb\xbf{"theme": "dark"}',
    # Saved in the Korean ANSI code page rather than UTF-8.
    "not_utf8": b'{"theme": "dark", "custom_message": "\xb0\xe8\xbc\xd3"}',
    "trailing": b'{"theme": "dark"} {"theme": "light"}',
    "too_large": b'{"theme": "dark", "custom_message": "' + b"a" * settings.MAX_SETTINGS_BYTES + b'"}',  # past the bound (4 MB from v0.6.23)
    # v0.6.10: the Design, read in the same parse as the theme, exactly as the settings layer reads it.
    "design": b'{"theme": "dark", "design": "classic"}',
    "design_only": b'{"design": "plain"}',
    # v0.6.10's Still, which the window reads as Soft with Reduce motion on, as the settings layer does
    # (settings._migrate), in the same parse - whatever Reduce motion said beside it, and with or without a version.
    "design_still": b'{"theme": "light", "design": "still"}',
    "design_still_motion_off": b'{"config_version": 2, "design": "still", "reduce_motion": false}',
    # v0.6.11: Reduce motion, read in the same parse, as settings.load reads it - true exactly.
    "motion": b'{"reduce_motion": true, "theme": "dark"}',
    "motion_off": b'{"config_version": 2, "reduce_motion": false, "design": "plain"}',
    "motion_not_a_bool": b'{"reduce_motion": "true", "design": "classic"}',
    "motion_damaged": b'{"reduce_motion": true, "theme": "dark"',
    "design_still_other_case": b'{"design": "Still"}',
    "design_other_case": b'{"theme": "dark", "design": "Classic"}',
    "design_not_a_string": b'{"design": 1}',
    "design_null": b'{"design": null, "theme": "light"}',
    "design_damaged": b'{"theme": "dark", "design": "plain"',
    "design_bom": b'\xef\xbb\xbf{"theme": "dark", "design": "plain"}',
}
OUTCOMES = ("cancelled", "delivered_legacy", "exhausted", "failed_terminal", "handed_over", "no_progress",
            "outcome_unverified", "recovered", "recovery_failed", "stopped_by_user", "submission_unknown", "superseded")


class WindowThemeTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        folder = tempfile.TemporaryDirectory()
        cls.addClassCleanup(folder.cleanup)
        cls.work = Path(folder.name)
        for name, raw in STORED.items():
            config = cls.work / ("stored-" + name) / "config"
            config.mkdir(parents=True)
            if raw is not None:
                (config / "settings.json").write_bytes(raw)
        result = subprocess.run(
            ["cargo", "test", "-j", "3", "--locked", "-p", "car-window", "--lib",
             "python_appearance_cases", "--", "--ignored", "--nocapture"],
            cwd=RUST, env=dict(os.environ, CAR_APPEARANCE_CASES=str(cls.work)), timeout=900,
            stdout=subprocess.PIPE, text=True, encoding="utf-8", check=True,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        cls.answer = {"stored": {}, "storedDesign": {}, "storedMotion": {}}
        cls.colours, cls.radii, cls.shadows = {}, {}, {}
        for line in result.stdout.splitlines():
            fields = line.split()
            if fields[:1] == ["case"]:
                _, name, theme, design, reduced = fields
                key = name.removeprefix("stored-")
                cls.answer["stored"][key] = theme
                cls.answer["storedDesign"][key] = design
                cls.answer["storedMotion"][key] = {"true": True, "false": False}[reduced]
            elif fields[:1] in (["colour"], ["radius"], ["shadow"]):
                kind, design, theme, part, *values = fields
                key = design, theme, part.lower()
                if kind == "colour":
                    cls.colours[key] = values[0]
                elif kind == "radius":
                    cls.radii[key] = float(values[0])
                else:
                    token, dx, dy, blur, alpha, inset = values
                    cls.shadows.setdefault(key, []).append(
                        (token, float(dx), float(dy), float(blur), float(alpha), inset == "true"))

    def test_the_stored_theme_is_read_as_the_settings_layer_reads_it(self):
        """Before the first control exists, from the settings file, as settings.load reads the same file for
        the bridge. A file the two read differently opened the window in one theme and had its first settings
        read reopen it in the other, every time it was opened."""
        for name in STORED:
            path = self.work / ("stored-" + name) / "config" / "settings.json"
            expected = settings.theme_preference(settings.load(path))
            with self.subTest(name):
                self.assertEqual(self.answer["stored"][name], expected)
        # Spelled out: a file the settings layer does not read is its defaults, "system", even where it says dark.
        for name in ("bom", "not_utf8", "trailing", "too_large", "damaged", "missing"):
            with self.subTest(refused=name):
                self.assertEqual(self.answer["stored"][name], "system")
        for name, theme in (("dark", "dark"), ("light", "light"), ("whitespace", "light"), ("versioned", "dark")):
            with self.subTest(read=name):
                self.assertEqual(self.answer["stored"][name], theme)

    def test_the_stored_design_is_read_as_the_settings_layer_reads_it_in_the_same_parse_as_the_theme(self):
        """v0.6.10. Both come out of one read of the file: a file the settings layer does not read is its defaults for
        both, and a design that is not one of them, exactly, is Soft - as settings.design_preference has it, v0.6.10's
        Still among them."""
        for name in STORED:
            path = self.work / ("stored-" + name) / "config" / "settings.json"
            loaded = settings.load(path)
            with self.subTest(name):
                self.assertEqual(self.answer["storedDesign"][name], settings.design_preference(loaded))
                self.assertEqual(self.answer["stored"][name], settings.theme_preference(loaded))
                self.assertIs(self.answer["storedMotion"][name], loaded["reduce_motion"])
        for name, theme, design in (("design", "dark", "classic"), ("design_only", "system", "plain"),
                                    ("design_still", "light", "soft"), ("design_other_case", "dark", "soft"),
                                    ("design_not_a_string", "system", "soft"), ("design_null", "light", "soft"),
                                    ("design_damaged", "system", "soft"), ("design_bom", "system", "soft"),
                                    ("dark", "dark", "soft"), ("missing", "system", "soft")):
            with self.subTest(spelled=name):
                self.assertEqual((self.answer["stored"][name], self.answer["storedDesign"][name]), (theme, design))
        for name, motion in (("design_still", True), ("design_still_motion_off", True), ("motion", True),
                             ("motion_off", False), ("motion_not_a_bool", False), ("motion_damaged", False),
                             ("design_still_other_case", False), ("design", False), ("missing", False)):
            with self.subTest(motion=name):
                self.assertIs(self.answer["storedMotion"][name], motion)
        prefs = (WINDOW / "app/preferences.rs").read_text(encoding="utf-8")
        self.assertIn(f'text(map, "design") == Some("{settings.FOLDED_DESIGN}")', prefs)
        self.assertEqual(prefs.count('stored(root.join("config/settings.json"))'), 1)
        self.assertEqual(prefs.count("std::fs::read(file)"), 1)
        self.assertEqual(prefs.count("json::from_slice(&bytes)"), 1)

    def test_each_design_keeps_the_panels_palette_shadows_and_corners(self):
        system = ["Window", "WindowText", "WindowFrame", "Control", "GrayText", "Highlight", "HighlightText"]
        self.assertEqual(brand.DESIGNS, ("soft", "classic", "plain"))
        for design in brand.DESIGNS:
            for theme in ("light", "dark", "contrast"):
                with self.subTest(design=design, theme=theme):
                    contrast = theme == "contrast"
                    for field, token in TOKENS.items():
                        if contrast:
                            expected = "#%02X0000" % (1 + system.index(SYSTEM[field]))
                        elif token is None:
                            expected = brand.card_ground(theme, design)
                        else:
                            expected = brand.palette(theme, design)[token]
                        self.assertEqual(self.colours[design, theme, field.lower()], expected.upper(), field)
                    drawn = "soft" if contrast else design
                    for role in ("card", "control", "small", "check"):
                        radius = self.radii[design, theme, role]
                        self.assertEqual(radius, brand.design_radii(drawn)[role])
                        self.assertLessEqual(radius, brand.RADII[role])
                    for recipe in ("card", "control", "inset"):
                        shadows = brand.SHADOWS[theme][recipe] if not contrast and design == "soft" else ()
                        self.assertEqual(self.shadows.get((design, theme, recipe), []),
                                         [(s.token, s.dx, s.dy, s.blur, s.alpha, s.inset) for s in shadows])
        self.assertNotEqual(self.colours["soft", "dark", "card"], self.colours["soft", "dark", "surface"])

    def test_version_text_and_outcome_graphics_have_contrast(self):
        for theme in ("light", "dark"):
            card = self.colours["soft", theme, "card"]
            for ink in (self.colours["soft", theme, "secondary"], EDITION_INK[theme]):
                self.assertGreaterEqual(brand.contrast(ink, card), 4.5)
            for token in ("accent", "warning", "paused"):
                self.assertGreaterEqual(brand.contrast(self.colours["soft", theme, token], card), 3.0)

    def test_each_outcome_s_bar_is_the_colour_of_its_part_in_the_success_rate(self):
        """The Statistics page draws each outcome's bar in one of three colours, by what it means for the success rate
        (the maintainer, 2026-11-08): the accent for a success (recovered, superseded, a legacy delivery), the warning colour for an outcome the rate counts as not
        succeeded, a muted slate (paused) for one it leaves out - and for a group the window does not know. Which is
        which is the statistics answer's outcome_groups, the rule the rate's denominator is summed by, never a second
        list in the window. Each reads at 3:1 or better on the card, as a graphic must, in light and in dark."""
        from codex_auto_resume.store import Store
        with tempfile.TemporaryDirectory() as temp, Store(Path(temp) / "state") as store:
            stats = store.statistics()
        self.assertEqual(sorted(stats["outcomes"]), sorted(OUTCOMES), "every outcome the store counts")
        groups = stats["outcome_groups"]
        self.assertEqual(sorted(groups), sorted(OUTCOMES), "a group for every outcome")
        self.assertEqual([code for code in OUTCOMES if groups[code] == "success"],
                         ["delivered_legacy", "recovered", "superseded"])
        self.assertEqual(sorted(code for code in OUTCOMES if groups[code] == "failure"),
                         ["exhausted", "failed_terminal", "no_progress", "outcome_unverified", "recovery_failed",
                          "submission_unknown"])
        self.assertEqual(sorted(code for code in OUTCOMES if groups[code] == "other"),
                         ["cancelled", "handed_over", "stopped_by_user"])


class ThemeSourceRuleTests(unittest.TestCase):
    def test_the_window_adopts_the_look_before_paint_and_follows_the_dark_frame(self):
        main = (WINDOW / "app.rs").read_text(encoding="utf-8")
        self.assertLess(main.index("let prefs ="), main.index("Skin::new("))
        self.assertIn("window.set_dark(prefs.theme.appearance() == Appearance::Dark)", main)
        edge = (CRATES / "car-platform/src/ui/edge.rs").read_text(encoding="utf-8")
        self.assertIn("contrast.dwFlags.contains(HCF_HIGHCONTRASTON)", edge)
        self.assertIn("DWMWINDOWATTRIBUTE(19)", edge)
        self.assertLess(edge.index("if !ask(DWMWA_USE_IMMERSIVE_DARK_MODE"), edge.index("ask(DARK_BEFORE_20H1"))
        self.assertIn("desktop::contrast()", (WINDOW / "app/preferences.rs").read_text(encoding="utf-8"))

    def test_the_version_is_text_and_each_shadow_has_its_own_side(self):
        self.assertIn("theme.colour(Token::Secondary)", (UI / "controls/pill.rs").read_text(encoding="utf-8"))
        self.assertIn("shadow.inset == (side == Side::In)", (UI / "paint/depth.rs").read_text(encoding="utf-8"))

    def test_reopen_waits_for_the_owner_and_the_new_frame(self):
        main = (WINDOW / "app.rs").read_text(encoding="utf-8")
        for guard in ("!plug.hold_reopen()", "!opens.blocked(&surface.book, &data)",
                      "reopen::Handoff::Resume", "drop(hold.take())", "reopen::Handoff::Close => return Ok"):
            self.assertIn(guard, main)

    def test_drawing_uses_themes_not_literal_colours(self):
        direct = re.compile(r'\bColour::(?:rgb|rgba)\(\s*\d|#[0-9a-fA-F]{6}\b|tokens::palette\(')
        for root in (UI / "controls", UI / "paint", WINDOW):
            for path in root.rglob("*.rs"):
                if "test" in path.stem or path.stem in ("audit", "gaps", "pill_pixels"):
                    continue
                text = path.read_text(encoding="utf-8")
                for line in text.splitlines():
                    if line.strip() == "#[test]":
                        break
                    if direct.search(line.split("//")[0]):
                        self.fail(f"{path.name} paints a colour directly: {line.strip()}")


if __name__ == "__main__":
    unittest.main()
