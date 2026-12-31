"""Calendar, panel and native day surfaces."""
from __future__ import annotations

from scripts.build import ref26
import json
from pathlib import Path
import subprocess
import unittest
from unittest import mock

from codex_auto_resume import brand
from codex_auto_resume.ui import popup as tray_popup
from codex_auto_resume.ui.popup import hidden as popup_hidden

ROOT = Path(__file__).resolve().parents[1]
LOOKS = tuple(brand.DAY_LOOKS)


class TheNumbersTests(unittest.TestCase):
    def test_seven_presses_each_within_the_gap(self):
        run = brand.PressRun()
        self.assertEqual([run.press(1800.0 * index) for index in range(7)], [False] * 6 + [True])
        self.assertFalse(run.press(1800.0 * 7), "and it starts again")

    def test_a_press_too_late_starts_again(self):
        run = brand.PressRun()
        moments = [0, 1000, 2000, 3801, 4000, 5000, 6000, 7000, 8000]
        self.assertEqual([run.press(float(at)) for at in moments], [False] * 9)

    def test_the_sweep_is_the_mocks(self):
        start = brand.sweep_at(0.0, brand.ease)
        self.assertEqual((start[0], start[1]), (0.0, 1.0))
        self.assertEqual(start[2], [(0.0, 0.0), (0.0, 0.0)])
        self.assertEqual(brand.sweep_at(735.0, brand.ease)[:2], (1.0, 1.0))
        self.assertEqual(brand.sweep_at(1050.0, brand.ease)[1], 0.0)
        self.assertGreater(brand.sweep_at(1000.0, brand.ease)[2][0][1], 0.0)
        self.assertEqual(brand.sweep_at(1900.0, brand.ease)[2], [(1.0, 0.0), (1.0, 0.0)])


class Fake:
    def __init__(self):
        self.calls = 0

    def __call__(self, *unused, **unused2):
        self.calls += 1


class PopupPressTests(unittest.TestCase):
    PLAN = {"items": [{"kind": "title_press", "rect": (40, 20, 160, 40)}]}

    def popup(self, reduced=False):
        made = tray_popup.Popup.__new__(tray_popup.Popup)
        made._reduced, made._contrast, made.visible, made._painted_plan = reduced, False, True, self.PLAN
        made._sync_frames, made._update = Fake(), Fake()
        made.model = mock.Mock(strings={"status.aside": "The sentence"})
        return made

    @staticmethod
    def at(x, y):
        return (y << 16) | x

    def press_seven(self, made, start=0.0):
        for index in range(7):
            made.title_pressed(self.at(60, 30), start + 1000.0 * index)

    def test_seven_presses_of_the_title_start_it_once(self):
        made = self.popup()
        for index in range(6):
            made.title_pressed(self.at(60, 30), 1000.0 * index)
        self.assertIsNone(made._sweep_since)
        made.title_pressed(self.at(60, 30), 6000.0)
        self.assertEqual(made._sweep_since, 6000.0)
        self.assertEqual(made._aside_from, 6000.0 + brand.SWEEP["aside_after_ms"])

    def test_a_press_anywhere_else_is_not_counted(self):
        made = self.popup()
        for index in range(7):
            made.title_pressed(self.at(300, 30), 1000.0 * index)
        self.assertIsNone(made._sweep_since)
        self.assertIsNone(made._aside_from)

    def test_with_motion_reduced_no_sweep_and_the_sentence_at_once(self):
        made = self.popup(reduced=True)
        self.press_seven(made)
        self.assertIsNone(made._sweep_since)
        self.assertEqual(made._aside_from, 6000.0)

    def test_the_sentence_stands_for_its_moment_and_the_state_line_returns(self):
        made = self.popup()
        with mock.patch.object(popup_hidden.time, "monotonic", return_value=100.0):
            made._aside_from = 100000.0 + 500.0
            self.assertEqual(made.aside_words("The state"), "The state", "not yet")
            made._aside_from = 100000.0 - 500.0
            self.assertEqual(made.aside_words("The state"), "The sentence")
            made._aside_from = 100000.0 - brand.SWEEP["aside_ms"] - 1.0
            self.assertEqual(made.aside_words("The state"), "The state")
            self.assertIsNone(made._aside_from)

    def test_it_reaches_nothing_but_the_window(self):
        source = (ref26.source("src/codex_auto_resume/ui/popup/hidden.py")).read_text(encoding="utf-8")
        for never in ("control", "perform", "_request_read", "open(", "journal", "log("):
            self.assertNotIn(never, source.replace("A mixin", ""))

    def test_the_title_is_no_target_so_a_press_on_it_does_what_it_always_did(self):
        renderer = tray_popup.Renderer()
        self.addCleanup(renderer.close)
        vm = tray_popup.view_model([], {"enabled": True}, {}, 1800000000.0)
        plan = renderer.layout(vm, 1.0, "en")
        title = [item for item in plan["items"] if item["kind"] == "title_press"][0]["rect"]
        self.assertIsNone(tray_popup.hit_test(plan["targets"], (title[0] + title[2]) // 2, (title[1] + title[3]) // 2))


class PopupSweepDrawnTests(unittest.TestCase):
    def setUp(self):
        self.renderer = tray_popup.Renderer()
        self.addCleanup(self.renderer.close)
        self.vm = tray_popup.view_model([], {"enabled": True}, {}, 1800000000.0)
        self.plan = self.renderer.layout(self.vm, 2.0, "en")
        self.halo = [item for item in self.plan["items"] if item["kind"] == "halo"][0]

    def frame(self, ms):
        self.renderer.sweep_ms = None
        self.renderer.draw(self.vm, self.plan, frame=tray_popup.halo("idle", 0.0))
        self.renderer.sweep_ms = ms
        return self.renderer.draw_halo(self.plan, tray_popup.halo("idle", 0.0)).pixels()

    def test_it_draws_round_the_light(self):
        self.assertNotEqual(self.frame(400.0), self.frame(None))

    def test_the_light_keeps_its_colour(self):
        width = self.plan["size"][0]
        centre = (int(self.halo["cy"]) * width + int(self.halo["cx"])) * 4
        self.assertEqual(self.frame(400.0)[centre:centre + 3], self.frame(None)[centre:centre + 3])

    def test_it_stays_in_its_room_clear_of_the_words(self):
        width = self.plan["size"][0]
        one, other = self.frame(1200.0), self.frame(None)
        right_of_room = int(self.halo["cx"] + self.halo["sweep_reach"] + 3)
        for y in range(self.plan["size"][1]):
            start = (y * width + right_of_room) * 4
            self.assertEqual(one[start:(y + 1) * width * 4], other[start:(y + 1) * width * 4], y)

    def test_the_seam_of_a_frame_is_the_band_kept_for_it(self):
        self.assertGreaterEqual(self.halo["sweep_reach"], self.halo["radius"] * 0.5)


class PanelTests(unittest.TestCase):
    SCRIPT = (ROOT / "src/codex_auto_resume/mcp/assets/panel.js").read_text(encoding="utf-8")

    def test_an_ordinary_page_carries_no_day(self):
        from codex_auto_resume.mcp import panel
        page = panel.settings_page(theme="light", text=1.0, face="Segoe UI")
        self.assertNotIn("__CODEX_AUTO_RESUME_DAY__=", page)
        self.assertIn('__CODEX_AUTO_RESUME_SWEEP__={"presses"', page)

    def test_a_days_page_carries_brands_own_list(self):
        from codex_auto_resume.mcp import panel
        page = panel.settings_page(theme="light", text=1.0, face="Segoe UI", day="chuseok")
        marker = "window.__CODEX_AUTO_RESUME_DAY__="
        data = json.JSONDecoder().raw_decode(page[page.index(marker) + len(marker):].replace("\\u003c", "<"))[0]
        self.assertEqual(data["elements"], json.loads(json.dumps(brand.scene_elements("chuseok"))))
        self.assertEqual(data["ground"], brand.DAY_LOOKS["chuseok"][2])

    def test_only_the_served_page_reads_the_date_and_no_picture_does(self):
        server = (ref26.source("src/codex_auto_resume/mcp/server.py")).read_text(encoding="utf-8")
        self.assertIn("settings_page(day=brand.day_look_at(time.time()))", server)
        shots = (ROOT / "scripts/build/make_screenshots.py").read_text(encoding="utf-8")
        self.assertNotIn("day=", shots[shots.index("mcpui.settings_page("):shots.index("mcpui.settings_page(") + 120])

    def test_the_script_reads_the_same_shapes_at_the_same_moments(self):
        art = self.SCRIPT[self.SCRIPT.index("// day-art begin"):self.SCRIPT.index("// day-art end")]
        cases = {look: brand.scene_elements(look) for look in LOOKS}
        program = art + ("var cases = %s; var out = {}; Object.keys(cases).forEach(function (look) {"
                         " out[look] = []; [0, 1.3, 9.7].forEach(function (t) { cases[look].forEach(function (e) {"
                         " out[look].push(dayElementAt(e, t)); }); }); });"
                         " process.stdout.write(JSON.stringify(out));" % json.dumps(cases))
        done = subprocess.run(["node", "-e", program], capture_output=True, text=True, encoding="utf-8", timeout=60,
                              creationflags=subprocess.CREATE_NO_WINDOW)
        self.assertEqual(done.returncode, 0, done.stderr[-400:])
        got = json.loads(done.stdout)
        for look in LOOKS:
            expected = [brand.element_at(element, seconds) for seconds in (0.0, 1.3, 9.7) for element in brand.scene_elements(look)]
            for (_, numbers, _, opacity), (_, python, _, alpha) in zip(got[look], expected):
                self.assertAlmostEqual(opacity, alpha, places=6, msg=look)
                for one, other in zip(numbers, python):
                    self.assertAlmostEqual(one, other, places=6, msg=look)

    def body(self, name):
        start = self.SCRIPT.index("function %s(" % name)
        return self.SCRIPT[start:self.SCRIPT.index("\n}\n", start)]

    def test_the_seventh_press_reaches_nothing_but_the_page(self):
        for name in ("versionPressed", "playSweep"):
            body = self.body(name)
            for never in ("callTool", "call(", "fetch(", "sendMessage", "control", "localStorage"):
                self.assertNotIn(never, body, name)
        self.assertIn("eyebrow.onclick = function () { versionPressed(); };", self.SCRIPT)
        self.assertEqual(self.SCRIPT.count("setTimeout("), 1, "the page's one clock")

    def test_held_still_there_is_no_sweep_and_the_sentence_still_shows(self):
        body = self.body("versionPressed")
        self.assertIn("if (!still) playSweep();", body)
        self.assertIn("window.__CODEX_AUTO_RESUME_ASIDE__ = [from, from + DAY_TABLE.sweep.aside_ms];", body)
        self.assertIn("still ? 0 : DAY_TABLE.sweep.aside_after_ms", body)
        held = self.body("pageHoldsStill")
        self.assertIn("prefers-reduced-motion: reduce", held)
        self.assertIn("data-motion", held)

    def test_the_scene_stands_past_the_words_and_is_absent_where_it_must_be(self):
        body = self.body("placeDayScene")
        self.assertIn("range.selectNodeContents(child);", body)
        # v0.6.24-beta.3 (W2): no day where the words leave it no room, and no scene where its main piece is not whole.
        self.assertIn("if (right - left < fadeMost / 2 + 24) return;", body)
        self.assertIn("shown = room >= 28", body)
        self.assertIn("pageHighContrast() || document.documentElement.getAttribute('data-design') === 'classic'", body)
        self.assertIn("var(--card-ground) 2px, transparent", body, "the first pixels are the card's own")
        self.assertIn("still ? [element[0], dayElementAt(element, 0)[1]", self.body("dayNode"), "held still, the scene's first instant")
        style = (ROOT / "src/codex_auto_resume/mcp/assets/panel.css").read_text(encoding="utf-8")
        for name in ("day-fall", "day-twinkle", "day-breathe", "day-drift", "day-sway", "day-flame", "day-arc", "day-ring", "day-head"):
            self.assertIn("@keyframes %s " % name, style)
        self.assertEqual(round(100 * brand.SWEEP["arc_ms"] / (brand.SWEEP["arc_ms"] + brand.SWEEP["arc_fade_ms"])), 70)

    def test_the_sentence_is_said_in_the_facts_line_and_the_words_are_the_catalogs(self):
        self.assertIn("if (saying) {", self.body("showFacts"))
        self.assertIn("now < aside[0] ? aside[0] : now < aside[1] ? aside[1] : null", self.body("watchClock"), "on the page's one clock")
        from codex_auto_resume.mcp import panel
        self.assertIn("status.aside", panel.panel_keys()[0])


class SourceTests(unittest.TestCase):
    def test_the_scene_obeys_the_motion_setting(self):
        source = (ROOT / "src/rust/crates/car-ui/src/days.rs").read_text(encoding="utf-8")
        self.assertIn('scene_frame(look, ms).unwrap_or_default()', source)
        self.assertIn('if clock.motion() == Motion::All {', source)

    def test_the_taskbar_mark_uses_the_days_icon_frames(self):
        source = (ROOT / "src/rust/crates/car-ui/src/controls/mark.rs").read_text(encoding="utf-8")
        self.assertIn('frames: IconFrames::new(size, 1, look).ok()?,', source)
        self.assertIn('made.look.as_deref() == look', source)
