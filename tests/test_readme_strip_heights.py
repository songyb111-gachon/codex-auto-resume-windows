"""The README's notification card and tray popup stand side by side, each over a taskbar strip: the strips look one height.

Both motion plans draw the strip the same height in pixels (scripts/build/motion/card-*.json and popup-*.json, "taskbar" "height"),
but the two pictures are not the same width, and the README shows each at a width of its own. The card was shown at half its
pixels and the popup at less, so the popup's strip looked thinner than the card's beside it (the maintainer, 2026-12-14). The
strip each <img> shows is the plan's height scaled by the shown width over the picture's width; the two must agree.

Nothing here reaches the network, an installation or the registry.
"""
from __future__ import annotations

import json
from pathlib import Path
import re
import struct
import sys
import unittest

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

from languages import both_languages  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
PAIR = re.compile(r'<img src="docs/images/(notification-card|tray-popup)-motion(-ko)?\.png"[^>]*?\swidth="(\d+)"')
PLAN = {"notification-card": "card", "tray-popup": "popup"}


def picture_width(path: Path) -> int:
    head = path.read_bytes()[:24]
    if head[:8] != b"\x89PNG\r\n\x1a\n":
        raise AssertionError("%s is not a PNG" % path.name)
    return struct.unpack(">I", head[16:20])[0]


def shown_strips(readme: str) -> dict[str, float]:
    """{"notification-card": shown strip height, "tray-popup": ...} for one README."""
    found = PAIR.findall((ROOT / readme).read_text(encoding="utf-8"))
    kinds = [kind for kind, _, _ in found]
    if sorted(kinds) != sorted(PLAN):
        raise AssertionError("%s should show the card and the popup once each, found %s" % (readme, kinds))
    strips = {}
    for kind, ko, shown in found:
        plan = json.loads((ROOT / "scripts" / "build" / "motion" / ("%s-%s.json" % (PLAN[kind], "ko" if ko else "en")))
                          .read_text(encoding="utf-8"))
        picture = ROOT / "docs" / "images" / ("%s-motion%s.png" % (kind, ko))
        strips[kind] = plan["taskbar"]["height"] * int(shown) / picture_width(picture)
    return strips


class StripHeightTests(unittest.TestCase):
    def readmes(self) -> list[str]:
        return ["README.md"] + (["README.ko.md"] if both_languages() else [])

    def test_the_two_strips_look_one_height(self):
        for readme in self.readmes():
            with self.subTest(readme=readme):
                strips = shown_strips(readme)
                self.assertAlmostEqual(strips["notification-card"], strips["tray-popup"], delta=0.5,
                                       msg="%s shows the card's strip %.1f px high and the popup's %.1f px: give the "
                                           "popup's <img> the width that scales it as the card's is scaled" %
                                           (readme, strips["notification-card"], strips["tray-popup"]))

    def test_a_thinner_popup_strip_is_seen(self):
        # README.md is English on dev and main and Korean on the ko branch: take whichever popup it shows.
        popups = [found for found in PAIR.findall((ROOT / "README.md").read_text(encoding="utf-8")) if found[0] == "tray-popup"]
        self.assertEqual(len(popups), 1, "README.md should show the tray popup once")
        _, ko, shown = popups[0]
        plan = json.loads((ROOT / "scripts" / "build" / "motion" / ("popup-%s.json" % ("ko" if ko else "en"))).read_text(encoding="utf-8"))
        popup = plan["taskbar"]["height"] * (int(shown) - 44) / picture_width(ROOT / "docs" / "images" / ("tray-popup-motion%s.png" % ko))
        self.assertGreater(abs(shown_strips("README.md")["notification-card"] - popup), 0.5,
                           "a popup shown 44 px narrower must read as a thinner strip")


if __name__ == "__main__":
    unittest.main()
