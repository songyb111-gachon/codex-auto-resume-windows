from pathlib import Path
import re
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import advancedcase as ac
from pagecase import Bridge, PageCase, native_request
from codex_auto_resume_advanced.control import sendnow

THREAD = ac.THREAD

ROOT = Path(__file__).resolve().parents[3]
WINDOW = ROOT / "src/advanced/rust/crates/car-adv-window/src"


class NativeWindowTests(unittest.TestCase):
    def test_clear_history_freezes_the_selected_generation_and_reports_kept_rows(self):
        source = (WINDOW / "schedule.rs").read_text(encoding="utf-8")
        self.assertIn('fields([("prompts", Value::Array(ids)), ("generation", generation)])', source)
        self.assertIn('call("clear-history", args, true)', source)
        self.assertIn('let args = fields([("recoveries", ids.into())]);', source)
        self.assertIn('call("advanced-prompts-clear-done", args, true)', source)
        self.assertIn('"done.cleared_kept"', source)

    def test_select_the_saved_row_and_cancel_only_its_kind(self):
        source = (WINDOW / "schedule.rs").read_text(encoding="utf-8")
        self.assertIn('Part::Row(s.saved.take()?)', source)
        self.assertIn('("message", "schedule.cancel") => ("advanced-prompt-cancel", "prompt")', source)
        self.assertIn('("rule", "schedule.cancel") => ("advanced-reset-cancel", "rule")', source)

    def test_history_uses_the_send_mode_and_completion_order(self):
        source = (WINDOW / "joined.rs").read_text(encoding="utf-8")
        self.assertIn('"scheduled.mode.queue"', source)
        self.assertIn('"scheduled.mode.wait"', source)
        self.assertIn('history.sort_by(|a, b| b.0.total_cmp(&a.0))', source)


class BridgeTests(unittest.TestCase):
    def test_an_edit_keeps_the_due_time_and_clear_removes_only_completed_messages(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(sendnow, "wake", return_value=True):
            bridge = Bridge(Path(folder))
            try:
                PageCase.watched(bridge, "prompt_queue", state="armed")

                def submit(words, edit=None):
                    card = bridge("advanced-prompts", {})["result"]
                    args = native_request(bridge, "schedule", "prompt_queue", thread=THREAD, words=words,
                                          now=ac.NOW, card=card, edit=edit)
                    self.assertEqual(args["while_running"], "wait")
                    command = "advanced-prompt-edit" if edit else "advanced-prompt-add"
                    # The released Python reference predates request identity and edit revisions.
                    # Check all native keys first, including both protections it cannot consume.
                    schema = (WINDOW.parents[1] / "car-adv-control/src/surfaces.rs").read_text(encoding="utf-8")
                    variant = "AdvancedPromptEdit" if edit else "AdvancedPromptAdd"
                    keys = schema.split(f"B::{variant} => &[", 1)[1].split("]", 1)[0]
                    self.assertLessEqual(set(args), set(re.findall(r'"(\w+)"', keys)))
                    if edit:
                        self.assertEqual(args.pop("revision"), edit)
                    else:
                        self.assertRegex(args.pop("request_id"), r"^[a-f0-9]{32}$")
                    result = bridge(command, args)["result"]
                    self.assertTrue(result["done"], result)
                    return result

                waiting = submit("First draft")["prompt"]
                done = submit("Delivered")["prompt"]
                bridge.plug.runtime.state.change_prompt(done, state="done", reason="delivered", finished_at=ac.NOW)
                listing = bridge("advanced-prompts", {})["result"]
                before = next(r for r in listing["prompts"] if r["prompt_id"] == waiting)
                after = submit("Edited draft", before)
                changed = next(r for r in after["prompts"] if r["prompt_id"] == waiting)
                self.assertEqual((changed["words"], changed["due_at"]), ("Edited draft", before["due_at"]))
                cleared = bridge("advanced-prompts-clear-done",
                                 {"prompts": [done], "generation": after["generation"]})["result"]
                self.assertTrue(cleared["done"], cleared)
                remaining = bridge("advanced-prompts", {})["result"]["prompts"]
                self.assertEqual([row["prompt_id"] for row in remaining], [waiting])
            finally:
                bridge.close()


if __name__ == "__main__":
    unittest.main()
