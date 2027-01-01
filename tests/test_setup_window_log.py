"""The window and the handover keep one setup log.

car-installer's carrier tests exercise unpacking, both script streams, progress,
switches, exit status and cleanup across consecutive window runs.
"""
from pathlib import Path
import unittest

CRATES = Path(__file__).resolve().parents[1] / "src" / "rust" / "crates"
INSTALLER = CRATES / "car-installer" / "src"


class SourceTests(unittest.TestCase):
    def test_the_window_runs_through_the_log_and_the_name_is_the_handovers(self):
        live = (INSTALLER / "live.rs").read_text(encoding="utf-8")
        self.assertIn("let args = answered.switches(&refs(&args));\n"
                      "        archive.logged(answered.confirmation(), &args, &mut |d| updates.tell(d))", live)
        self.assertNotIn("archive.start(", live)
        carrier = (INSTALLER / "carrier.rs").read_text(encoding="utf-8")
        logged = carrier.split("pub fn logged(", 1)[1].split("\n    }", 1)[0]
        self.assertLess(logged.index("fresh_log(&temp)"), logged.index("self.start(&temp, &Route::Window"))
        self.assertLess(logged.index("self.start("), logged.index("out.ended(code)"))
        self.assertIn('temp.join("CodexAutoResume-Setup.log")', carrier)
        handover = (CRATES / "car-place" / "src" / "lib.rs").read_text(encoding="utf-8")
        self.assertIn('pub const SETUP_LOG: &str = "CodexAutoResume-Setup.log";', handover)


if __name__ == "__main__":
    unittest.main()
