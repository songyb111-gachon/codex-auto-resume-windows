"""The Dashboard asks a peer before opening a bridge. Native request cases live in start.rs."""
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))
from codex_auto_resume.win import handover  # noqa: E402

CRATES = ROOT / "src/rust/crates"


class StartSourceTests(unittest.TestCase):
    def test_an_accepted_request_returns_before_a_bridge_or_window_is_built(self):
        opening = (CRATES / "car-window/src/app/opening.rs").read_text(encoding="utf-8")
        begin = opening.split("fn begin(", 1)[1]
        self.assertLess(begin.index("match start::first("), begin.index("match route("))
        self.assertIn("start::hand_over(args, request, false)", opening)
        self.assertRegex(begin, r"match route\(\s*exe,\s*args,\s*&request,\s*start::ask_peer,\s*start::host,")
        self.assertLess(begin.index("Err(code) => return code", begin.index("match route(")),
                        begin.index("open(root, request, plug"))
        start = (CRATES / "car-window/src/start.rs").read_text(encoding="utf-8")
        self.assertRegex(start, r"peer::to_an_open_one\(\s*&exe.to_string_lossy\(\),\s*ask.page.as_deref\(\),")

    def test_the_sender_matches_the_receiver_and_never_asks_its_own_window(self):
        peer = (CRATES / "car-platform/src/ui/peer.rs").read_text(encoding="utf-8")
        self.assertIn(".filter(|(_, process)| *process != std::process::id())", peer)
        send = (CRATES / "car-platform/src/handover.rs").read_text(encoding="utf-8")
        self.assertIn(f'FORMS_CLASS: &str = "{handover.FORMS_CLASS}";', send)
        for step in ["GetWindow(window, GW_OWNER)", "starts_with(FORMS_CLASS)",
                     "spelled(&image) == search.target", "dwData: OPEN_REQUEST_MARK,",
                     "answer == OPEN_REQUEST_TAKEN"]:
            self.assertIn(step, send)


if __name__ == "__main__":
    unittest.main()
