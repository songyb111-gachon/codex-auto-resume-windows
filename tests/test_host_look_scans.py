"""Source rules of the host's drawing (seat ui2, P6-DESIGN 3.4 "scan"): twins of tests/test_tray_menu_no_glow.py
SourceTests and tests/test_day_wide_cards.py NotificationCardTests' source rule.

SourceTests: the original reads the Python's sources: the menu's drawing (menuwindow.MenuRenderer.draw_menu) asks for no lift on its
card and no inset light, and the popup's renderer keeps its `_lift(..., lights=True)` with no caller turning the lights
off. Here the same three rules over the host's own drawing (gui/SurfaceDrawn.cs `DrawMenu`, gui/SurfaceRenderer.cs `Lift`),
found by their braces. NoGlowTests themselves run on the host through the plan proxy (a test's own MenuRenderer() is the
C#'s SurfaceRenderer drawing the menu: tests/rustdiff/planproxy.py HostMenuRenderer).

The day on the notification card: the original reads ui/tray/cards.py (the icon hands the card a day only when it reads
the date, `days`) and ui/card/card.py (the card takes it only out of High Contrast and in a design other than Classic).
Here the host's: TrayIcon.CardLook (gui/TrayIcon.cs) and NoticeCard's constructor (gui/CardWindow.cs).

Pure Python, stdlib only; it reads the host's sources and runs nothing.
"""
from __future__ import annotations

from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]


def method(source: str, name: str) -> str:
    """The declaration of method or constructor `name` in gui/`source` and its body, by its braces (never a call: a
    modifier first)."""
    text = (ROOT / "gui" / source).read_text(encoding="utf-8")
    found = re.search(r"(?m)^[ \t]*(?:(?:internal|private|public|static|protected|override)[ \t]+)+"
                      r"(?:[\w\.\?\[\]]+(?:<[^\n()]*?>)?[ \t]+)?%s[ \t]*\(" % re.escape(name), text)
    if found is None:
        raise AssertionError("gui/%s declares no %s" % (source, name))
    depth, at = 0, text.index("{", found.end())
    for index in range(at, len(text)):
        depth += {"{": 1, "}": -1}.get(text[index], 0)
        if depth == 0:
            return text[found.start():index + 1]
    raise AssertionError("gui/%s: %s has no end" % (source, name))


class MenuSourceOnHostTests(unittest.TestCase):
    def test_only_the_menu_leaves_the_lit_edge_out(self):
        menu = method("SurfaceDrawn.cs", "DrawMenu")
        self.assertIn("paint.FillRound(card, radius, ground);", menu, "the scan reads the menu's own drawing")
        self.assertNotIn('Lift(paint, "card"', menu)
        self.assertNotIn("Inner(paint", menu)
        lift = method("SurfaceRenderer.cs", "Lift")
        self.assertIn("bool lights = true)", lift.splitlines()[0])
        renderer = "\n".join((ROOT / "gui" / name).read_text(encoding="utf-8")
                             for name in ("SurfaceRenderer.cs", "SurfaceDrawn.cs"))
        calls = re.findall(r"\bLift\(paint,[^;]*\);", renderer)
        self.assertTrue(calls, "the popup and the cards lift something")
        self.assertEqual([call for call in calls if re.search(r",\s*(?:lights:\s*)?false\)", call)], [],
                         "the popup and the cards keep their highlights")



class DayOnHostTests(unittest.TestCase):
    def test_the_card_s_host_gives_the_day_only_from_the_watcher_s_icon(self):
        look = method("TrayIcon.cs", "CardLook")
        self.assertIn("string day = Days ? TipCard.DayLookAt(Now()) : null;", look)
        self.assertIn('if (!string.IsNullOrEmpty(day)) drawn["day"] = day;', look)
        card = method("CardWindow.cs", "NoticeCard")
        self.assertIn('object day = SurfaceRender.Field(drawn, "day");', card)
        self.assertIn('if (SurfaceMath.Truthy(day) && !SurfaceMath.Truthy(SurfaceRender.Field(drawn, "contrast")) '
                      '&& design != "classic")', card)
        self.assertIn('Vm["scene"] = day;', card)


if __name__ == "__main__":
    unittest.main()
