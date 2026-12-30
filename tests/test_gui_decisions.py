"""Native decision wiring. The record and exit-code matrices run against
car-window actions/gaps.rs and maintenance/gaps.rs without a live installation.
"""
from pathlib import Path
import unittest


WINDOW = Path(__file__).resolve().parents[1] / "src/rust/crates/car-window/src"


class DecisionTests(unittest.TestCase):
    def test_retry_and_reset_require_a_real_selection(self):
        actions = (WINDOW / "actions.rs").read_text(encoding="utf-8")
        offered = actions.split("pub fn offered(", 1)[1].split("\n    }", 1)[0]
        self.assertRegex(offered, r"let Some\(r\) = row\.filter\(\|m\| real\(m\)\) else \{\s*return false;")
        self.assertIn("Retry => retry(r, now)", offered)
        self.assertIn('text(r, "code") == Some("exhausted")', offered)
        self.assertIn('number(r, "budget_resets_left") > 0.', offered)
        self.assertIn('Reset => ("confirm.reset", w.s("action.reset_budget"), false)', actions)

    def test_repair_distinguishes_a_completed_setup_from_bad_arguments(self):
        worker = (WINDOW / "maintenance/worker.rs").read_text(encoding="utf-8")
        self.assertIn('return Repair::new("diag.repair_incomplete")', worker)
        self.assertIn('return Repair::new("diag.repair_busy")', worker)
        self.assertIn('Repair::parse(code, &printed, &errors)', worker)
        answer = (WINDOW / "maintenance/answer.rs").read_text(encoding="utf-8")
        # Exit 2 with a state line: the files are in place, but the check at the end did not pass. Not "done".
        self.assertRegex(answer, r'if code == 0 \{\s*Self::new\("diag.repair_done"\)\s*'
                                 r'\} else if code == 2 && out\.contains\("state: "\) \{\s*'
                                 r'Self::new\("msg.setup_unconfirmed"\)')

    def test_overview_counts_only_started_turns_as_running(self):
        data = (WINDOW / "data.rs").read_text(encoding="utf-8")
        counts = data.split("impl Counts {", 1)[1].split("\n}", 1)[0]
        self.assertIn('"scheduled"', counts)
        self.assertIn('if Self::is_waiting(', counts)
        self.assertRegex(counts, r'else if row\.code\(\)\.and_then\(Str::as_str\) == Some\("turn_running"\)'
                                 r' \{\s*counts\.running \+= 1')


if __name__ == "__main__":
    unittest.main()
