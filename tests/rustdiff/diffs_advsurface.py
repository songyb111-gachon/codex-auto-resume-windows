"""The advanced surfaces: every answer of `surfaces.answer` over the scenarios of advsurface.py, the
reference tag's on its own and car-adv's through the advanced proxy, line by line (advsurface.py says how)."""
from __future__ import annotations

import json
import unittest

from rustdiff import advsurface, intended


class AdvSurfaceDiff(unittest.TestCase):
    """Status, tray and diagnostics; every bridge command; the MCP tools - over eight
    homes, on the bundled reference Python."""

    def test_every_answer_is_the_tags(self):
        python, python_error, python_rc = advsurface.run(False)
        rust, rust_error, rust_rc = advsurface.run(True)
        self.assertEqual(python_rc, 0, python_error)
        self.assertEqual(rust_rc, 0, rust_error)
        self.assertGreater(len(python), 150, "the scenarios ran to their end")
        views = {"6.view codex", "6.view sleep", "6.view hibernate", "6.view off",
                 "6.view shut_down", "6.view shut_down off"}
        actions = {"6.arm sleep", "6.arm hibernate", "6.arm shut_down"}
        for number, (want, got) in enumerate(zip(python, rust), 1):
            # Windows may refuse an arm (no hibernation on CI). Every view and every successful arm
            # names the same running task. Check that list, then compare the entire remaining line.
            label, _, answer = want.partition(" {")
            if label in views or (label in actions and '"done": true' in answer):
                views.discard(label)
                before = json.loads("{" + answer)["running"]
                after = json.loads("{" + got.partition(" {")[2])["running"]
                intended.held(self, "6.running", before, after, message=label)
                old = '"running": ' + json.dumps(before, ensure_ascii=False)
                new = '"running": ' + json.dumps(after, ensure_ascii=False)
                self.assertEqual(got.replace(new, old, 1), want, label)
            elif want != got:
                intended.held(self, label if label.startswith("6.") else "line %d" % number, want, got)
        self.assertFalse(views, "missing task views: %s" % sorted(views))
        self.assertEqual(len(python), len(rust))


if __name__ == "__main__":
    unittest.main()
