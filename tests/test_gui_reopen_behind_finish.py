"""A window reopened by setup stays behind the active window without taking its keyboard or becoming topmost."""

import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1] / "src" / "rust" / "crates"


class NativeTests(unittest.TestCase):
    def test_placement_before_and_after_show_never_activates_or_raises(self):
        source = (ROOT / "car-window/src/app.rs").read_text(encoding="utf-8")
        opening = (ROOT / "car-window/src/app/opening.rs").read_text(encoding="utf-8")
        # It is placed before it is shown, only where the request says so.
        before = source.split("let behind = position(&request, probe.is_some(), || {", 1)[1]
        self.assertEqual(before.split("});", 1)[0].strip(), "window.stand_behind_front();")
        self.assertIn("show(&window, &request, behind);", before)
        position = opening.split("pub(super) fn position(", 1)[1].split("\nfn begin(", 1)[0]
        self.assertIn("let behind = !probe && request.behind(false);", position)
        self.assertRegex(position, r"if behind \{\s*stand\(\)\s*\}\s*behind\s*\}")
        # Shown there, with its input held through a maximise, it is placed again and never comes forward.
        show = opening.split("pub(super) fn show(", 1)[1].split("pub(super) fn motion(", 1)[0]
        self.assertIn("(behind && request.maximized).then(|| window.hold_input())", show)
        shown = show.split("window.show(presentation(behind, request.maximized, window.enabled()));", 1)[1]
        self.assertRegex(shown, r"^\s*if behind \{\s*window\.stand_behind_front\(\);\s*\} else if request\.front\(false\) \{"
                                r"\s*window\.come_forward\(\);\s*\}")
        self.assertEqual(show.count("come_forward"), 1)
        peer = (ROOT / "car-platform/src/ui/peer.rs").read_text(encoding="utf-8")
        front = peer.split("fn stands_before(", 1)[1].split("#[cfg(test)]", 1)[0]
        for guard in ("front.visible", "!front.ours", "!front.minimised", "!front.topmost",
                      "front.is_invalid() || front == window", "process == std::process::id()",
                      "visible: native::visible(front)", "minimised: native::minimised(front)",
                      "native::extended_style(front) as u32 & WS_EX_TOPMOST.0 != 0", "&& order_after(window, front)"):
            self.assertIn(guard, front)
        order = " ".join(peer.split("fn order_after(", 1)[1].split("\n}", 1)[0].split())
        self.assertIn("native::position( window, Some(order), [0; 4], SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,", order)
        # What each of those asks of Windows.
        self.assertIn("use crate::win::window as native;", peer)
        calls = (ROOT / "car-platform/src/win.rs").read_text(encoding="utf-8").split("mod window {", 1)[1].split("\n}", 1)[0]
        for name, asked in {
            "visible": "IsWindowVisible(window)", "minimised": "IsIconic(window)",
            "extended_style": "GetWindowLongPtrW(window, GWL_EXSTYLE)",
            "position": "SetWindowPos(window, after, x, y, w, h, flags)",
        }.items():
            with self.subTest(name=name):
                self.assertIn(asked, calls.split("fn %s(" % name, 1)[1].split("\n    }", 1)[0])
        self.assertNotIn("HWND_TOPMOST", front)
