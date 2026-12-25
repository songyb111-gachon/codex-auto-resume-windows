"""A day's scene with no light is a flat disc, on the C# host (seat ui4, P6-DESIGN 3.4 "drawn").

The twin of tests/test_gui_v0623_days.py PopupSceneTests' `test_no_light_is_a_flat_disc`: the original's own body, run
alone (its class's renderer is not what it reads), with brand.scene_frame - the shapes the test reads - the host's
(src/gui/SurfaceDays.cs SceneFrame, asked of the plan probe: tests/rustdiff/PlanProbe.cs `scene_frame`, each shape as brand's
(kind, numbers, colour, opacity)) for the length of the test.

Mutation check (CAR_PLAN_MUTATE, never set otherwise): `scenelit` hands back every circle of the host's scene a tenth less
opaque - a disc that is no longer flat.

No window is made: the probe answers the shapes in memory.
"""
from __future__ import annotations

import os
from pathlib import Path
import sys
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
for _path in (str(ROOT / "tests"), str(ROOT / "tests" / "rustdiff")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

import planproxy  # noqa: E402
import test_gui_v0623_days as original  # noqa: E402  (a module name: its classes are not collected here)


def host_scene_frame(look, milliseconds):
    """brand.scene_frame as the host draws a day's scene: src/gui/SurfaceDays.cs SceneFrame."""
    shapes = [(kind, list(numbers), colour, float(opacity))
              for kind, numbers, colour, opacity in planproxy.PROBE.ask("scene_frame", look=look, ms=float(milliseconds))]
    if os.environ.get("CAR_PLAN_MUTATE") == "scenelit":
        shapes = [shape[:3] + (shape[3] * 0.9,) if shape[0] == "circle" else shape for shape in shapes]
    return shapes


@unittest.skipUnless(os.name == "nt" and planproxy.CSC.is_file(), "the host's surfaces need the in-box C# compiler")
class PopupSceneOnHostTests(unittest.TestCase):
    """The original's body alone (its class's renderer is not what it reads, so none is made here)."""

    def test_no_light_is_a_flat_disc(self):
        with mock.patch.object(original.brand, "scene_frame", host_scene_frame):
            original.PopupSceneTests.test_no_light_is_a_flat_disc(self)

    def test_the_host_s_scene_is_brand_s(self):
        """The twin reads what brand says: the host's shapes, kind and colour for kind and colour, at a moment in."""
        for look in ("new_year", "chuseok"):
            with self.subTest(look=look):
                ours = host_scene_frame(look, 1234.0)
                theirs = original.brand_days.scene_frame(look, 1234.0)
                self.assertEqual([(shape[0], shape[2]) for shape in ours], [(shape[0], shape[2]) for shape in theirs])
                for one, other in zip(ours, theirs):
                    self.assertAlmostEqual(one[3], other[3], places=6)
                    for a, b in zip(one[1], other[1]):
                        self.assertAlmostEqual(a, b, places=6)


if __name__ == "__main__":
    unittest.main()
