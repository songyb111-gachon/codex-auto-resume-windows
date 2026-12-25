"""The tray story's motion picture held to the C# host's timing (S6.4f2, P6-DESIGN 3.4 "drawn").

Twin of tests/test_motion_tray_story.py StoryTests: two of its tests hold the picture's plan (scripts/build/motion_plan.py's frames)
to the popup's one-shot glide frame, `GLIDE_FRAME_MS` of the Python popup - the hover card fades in and the popup opens a
frame every 16 ms, as the product's own timers tick. On the host that number is src/gui/PopupMotion.cs GlideFrameMs, the
interval the C# popup's and menu's fade timers are set to. Here the same tests - their own bodies, through `super()` - run
with the Python module's constant replaced, for the length of each test, by the host's own value, asked of the C# through
the plan probe (tests/rustdiff/PlanProbe.cs `constant`), so the plan is held to what the host does.

And twin of DrawnTests' hover-card placement (S6.4f3): the card the picture shows is laid out by the host's own renderer
(planproxy.HostTipRenderer over src/gui/SurfaceDrawn.cs TipLayout), placed by src/gui/TipCard.cs TipPlace and held to
src/gui/TipPlan.cs TipGap, standing where the Python's TipRenderer, tip_place and TIP_GAP stood for the length of the test.

And (seat ui3) twin of tests/test_motion_popup.py PopupPlanTests' two that hold the popup's motion picture to the popup's
frame timer (`FRAME_MS` of the Python window: src/gui/PopupWindow.cs FrameMs on the host) and its one-shot glide frame (`GLIDE_FRAME_MS`):
their own bodies, with both constants the host's for the length of the test (PlanProbe `constant`).

No window is made: the probe answers constants and lays the card out in memory.
"""
from __future__ import annotations

import os
from pathlib import Path
import sys
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
for _path in (str(ROOT / "src"), str(ROOT / "tests"), str(ROOT / "tests" / "rustdiff")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

import planproxy  # noqa: E402
import test_motion_tray_story as original  # noqa: E402  (a module name: its classes are not collected here)
import test_motion_popup as motion_popup  # noqa: E402  (the same)


def host_glide_frame_ms() -> int:
    found = planproxy.PROBE.ask("constant", name="glide_frame_ms")
    if os.environ.get("CAR_PLAN_MUTATE") == "constant":     # the mutation check: a host one millisecond off
        found += 1
    elif os.environ.get("CAR_PLAN_MUTATE") == "constantdown":   # (ui3) and one the other way
        found -= 1
    return int(found)


@unittest.skipUnless(os.name == "nt" and planproxy.CSC.is_file(), "the host's surfaces need the in-box C# compiler")
class StoryOnHostTests(original.StoryTests):
    def setUp(self):
        from codex_auto_resume.ui.popup import motion
        patcher = mock.patch.object(motion, "GLIDE_FRAME_MS", host_glide_frame_ms())
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_the_card_fades_in_over_brands_transition_and_goes_at_once_where_the_popup_comes(self):
        super().test_the_card_fades_in_over_brands_transition_and_goes_at_once_where_the_popup_comes()

    def test_the_popup_opens_with_the_products_fade_and_rise_in_frames_of_16_ms(self):
        super().test_the_popup_opens_with_the_products_fade_and_rise_in_frames_of_16_ms()

    def test_the_constant_is_the_host_s(self):
        """What the two tests above read is the C#'s own value, not the Python module's."""
        from codex_auto_resume.ui.popup import motion
        self.assertEqual(motion.GLIDE_FRAME_MS, host_glide_frame_ms())


def host_tip_gap() -> int:
    """The hover card's gap from the taskbar and the icon on the host: src/gui/TipPlan.cs TipGap (PlanProbe `constant`)."""
    found = planproxy.PROBE.ask("constant", name="tip_gap")
    if os.environ.get("CAR_PLAN_MUTATE") == "constant":
        found += 1
    return int(found)


@unittest.skipUnless(os.name == "nt" and planproxy.CSC.is_file(), "the host's surfaces need the in-box C# compiler")
class DrawnOnHostTests(original.DrawnTests):
    """Twin of DrawnTests' hover-card placement (S6.4f3): the picture's card (scripts/build/motion_tip.py TipFrames.reading) laid
    out by the host's own renderer (src/gui/SurfaceDrawn.cs TipLayout, through planproxy.HostTipRenderer), placed by the
    host's TipCard.TipPlace, and held to the host's TipGap - the test's own body, through `super()`, with those three
    standing where the Python's TipRenderer, tip_place and TIP_GAP stood, for the length of the test. Nothing is shown:
    the probe lays the card out in memory."""

    def test_the_hover_card_stands_beside_the_icon_on_the_taskbar_s_side_as_the_product_places_it(self):
        from codex_auto_resume.ui.tray import tipcard, tipplan
        with mock.patch.object(tipcard, "TipRenderer", lambda: planproxy.host_tip_renderer(tipcard)),                 mock.patch.object(tipcard, "tip_place", planproxy.host_tip_place),                 mock.patch.object(tipplan, "TIP_GAP", host_tip_gap()):
            super().test_the_hover_card_stands_beside_the_icon_on_the_taskbar_s_side_as_the_product_places_it()

    def test_the_card_and_the_place_are_the_host_s(self):
        """What the test above reads is the C#'s: the renderer TipFrames makes, the place and the gap."""
        from codex_auto_resume.ui.tray import tipcard, tipplan
        import motion_tip
        with mock.patch.object(tipcard, "TipRenderer", lambda: planproxy.host_tip_renderer(tipcard)),                 mock.patch.object(tipcard, "tip_place", planproxy.host_tip_place),                 mock.patch.object(tipplan, "TIP_GAP", host_tip_gap()):
            tip = motion_tip.TipFrames("en", scale=2.0, work=self.work, monitor=self.monitor, box=self.anchor)
            try:
                self.assertIsInstance(tip.renderer, planproxy.HostTipRenderer)
                plan, _light, _where = tip.reading(0)
                self.assertIsInstance(plan, planproxy.HostPlan)
            finally:
                tip.close()
            self.assertEqual(tipplan.TIP_GAP, host_tip_gap())


# Only the twins run here: the rest of StoryTests and DrawnTests is the original module's.
for _twin, _first in ((StoryOnHostTests, original.StoryTests), (DrawnOnHostTests, original.DrawnTests)):
    for _name in [name for name in dir(_first) if name.startswith("test_")]:
        if _name not in _twin.__dict__:
            setattr(_twin, _name, None)
del _twin, _first, _name


def host_frame_ms() -> int:
    """The popup's frame timer on the host: src/gui/PopupWindow.cs FrameMs (PlanProbe `constant`)."""
    found = planproxy.PROBE.ask("constant", name="frame_ms")
    if os.environ.get("CAR_PLAN_MUTATE") == "constant":
        found += 1
    elif os.environ.get("CAR_PLAN_MUTATE") == "constantdown":
        found -= 1
    return int(found)


@unittest.skipUnless(os.name == "nt" and planproxy.CSC.is_file(), "the host's surfaces need the in-box C# compiler")
class MotionPopupPlanOnHostTests(unittest.TestCase):
    """Seat ui3: PopupPlanTests' two timer tests, their own bodies, with the Python window's FRAME_MS and the popup's
    GLIDE_FRAME_MS the host's own for the length of each (the plans themselves are the committed files: nothing of them
    reads either constant)."""

    def setUp(self):
        from codex_auto_resume.ui.popup import motion, window
        for target, name, value in ((window, "FRAME_MS", host_frame_ms()), (motion, "GLIDE_FRAME_MS", host_glide_frame_ms())):
            patcher = mock.patch.object(target, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)

    def test_a_press_waits_then_the_answer_glides_the_switch_for_brand_s_transition_time(self):
        motion_popup.PopupPlanTests.test_a_press_waits_then_the_answer_glides_the_switch_for_brand_s_transition_time(self)

    def test_a_frame_is_held_for_the_popup_s_own_timer_and_the_pointer_s_own_while_it_moves_or_clicks(self):
        motion_popup.PopupPlanTests.test_a_frame_is_held_for_the_popup_s_own_timer_and_the_pointer_s_own_while_it_moves_or_clicks(self)

    def test_the_constants_are_the_host_s(self):
        from codex_auto_resume.ui.popup import motion, window
        self.assertEqual((window.FRAME_MS, motion.GLIDE_FRAME_MS), (host_frame_ms(), host_glide_frame_ms()))


if __name__ == "__main__":
    unittest.main()
