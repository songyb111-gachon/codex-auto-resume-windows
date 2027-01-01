r"""v0.6.19: an administrator's MaxRecoveryAttempts is a ceiling, and the surfaces draw it as one.

managed.admit has kept any number of attempts up to the ceiling since v0.6.11, and the guide said so, but the
Dashboard's Settings and the panel in Codex greyed **Attempts per interruption** like a setting a key fixes, so
nobody could choose a lower number there. The schema now carries the ceiling on that setting
(managed.ceilings), and both surfaces keep the field editable, hold its maximum to the ceiling and say the
ceiling under it. A key that fixes a value - ForceObserveOnly, QuietHours, DisableStatusFile - still greys
its settings.

Nothing here reads this machine's registry: the one function that asks is stood in for, and the window is
built from the worktree's sources, never shown, with a bridge rooted where nothing is.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

from codex_auto_resume import l10n, managed, settings  # noqa: E402
from codex_auto_resume.control import policy as control_policy  # noqa: E402
from test_control import ControlTestCase  # noqa: E402
from test_mcpui_v064 import NODE, run_page, say, snapshot  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
NIGHT = {"quiet_hours_start": "22:00", "quiet_hours_end": "07:00", "quiet_hours_days": "every_day"}
FIXING = dict(force_observe_only=True, quiet_hours=(NIGHT,))


def entry(schema: list, name: str) -> dict:
    return next(item for item in schema if item["name"] == name)


class SchemaTests(ControlTestCase):
    def manage(self, **values):
        stand_in = patch.object(control_policy, "managed_policy", return_value=managed.Managed(**values))
        stand_in.start()
        self.addCleanup(stand_in.stop)

    def test_the_attempts_carry_their_ceiling(self):
        self.manage(max_recovery_attempts=3)
        attempts = entry(self.control.describe_settings(), "max_recovery_attempts")
        self.assertEqual((attempts["managed"], attempts["ceiling"]), (True, 3))
        self.assertEqual(managed.ceilings(managed.Managed(max_recovery_attempts=3)), {"max_recovery_attempts": 3})

    def test_a_key_that_fixes_a_value_carries_no_ceiling(self):
        self.manage(**FIXING, disable_status_file=True)
        marked = [item for item in self.control.describe_settings() if item.get("managed")]
        self.assertTrue(marked)
        self.assertEqual([item["name"] for item in marked if "ceiling" in item], [])
        self.assertEqual(managed.ceilings(managed.Managed(**FIXING)), {})

    def test_the_ceiling_is_all_admit_lets_through(self):
        """What the surfaces now offer is exactly what is stored: up to the ceiling, and nothing above."""
        held = managed.Managed(max_recovery_attempts=3)
        effective = {"max_recovery_attempts": 3}
        for value in (1, 2, 3):
            self.assertEqual(managed.admit({"max_recovery_attempts": value}, effective, held)[1], None)
        self.assertEqual(managed.admit({"max_recovery_attempts": 4}, effective, held)[1], "max_recovery_attempts")


def managed_schema(**values) -> list:
    """settings.describe() marked as describe_settings marks it under these keys."""
    held = managed.Managed(**values)
    decided, ceilings = managed.fields(held), managed.ceilings(held)
    return [dict(item, managed=True, **({"ceiling": ceilings[item["name"]]} if item["name"] in ceilings else {}))
            if item["name"] in decided else item for item in settings.describe()]


SEEN = """(function () {
  var seen = {};
  ['max_recovery_attempts', 'observe_only'].forEach(function (name) {
    var input = byId('car-' + name);
    seen[name] = {disabled: !!input.disabled, max: input.max === undefined ? null : Number(input.max),
                  value: input.type === 'checkbox' ? input.checked : Number(input.value)};
  });
  var attempts = byId('car-max_recovery_attempts');
  attempts.value = '9';
  seen.typedAbove = EDITORS['max_recovery_attempts']();
  attempts.value = '2';
  seen.typedBelow = EDITORS['max_recovery_attempts']();
  seen.note = ROOT_NODE.all(function (n) { return n.textContent === S['settings.managed_ceiling'].replace('{n}', '3'); }).length;
  return seen;
})()"""


@unittest.skipUnless(NODE, "the panel's script runs in Node")
class PanelTests(unittest.TestCase):
    def drawn(self, **values):
        data = snapshot(max_recovery_attempts=5)
        data["schema"] = managed_schema(**values)
        return run_page(say(SEEN), data=data)

    def test_the_attempts_stay_editable_below_the_ceiling(self):
        seen = self.drawn(max_recovery_attempts=3, **FIXING)
        attempts = seen["max_recovery_attempts"]
        self.assertFalse(attempts["disabled"], "a ceiling leaves the field the person's to lower")
        self.assertEqual(attempts["max"], 3)
        self.assertEqual(attempts["value"], 3, "a stored 5 is shown as the ceiling holds it")
        self.assertEqual((seen["typedAbove"], seen["typedBelow"]), (3, 2))
        self.assertGreaterEqual(seen["note"], 1, "the ceiling is said beside the field")
        self.assertTrue(seen["observe_only"]["disabled"], "a key that fixes a value still greys it")

    def test_with_no_key_nothing_changes(self):
        seen = self.drawn()
        self.assertFalse(seen["max_recovery_attempts"]["disabled"])
        self.assertEqual(seen["max_recovery_attempts"]["max"], 20)
        self.assertEqual(seen["typedAbove"], 9)


class WindowTests(unittest.TestCase):
    """settings/held_tests.rs drives the editable field to both limits."""

    def test_only_a_managed_integer_with_a_ceiling_remains_editable(self):
        model = (ROOT / "src/rust/crates/car-window/src/settings/model.rs").read_text(encoding="utf-8")
        self.assertIn('yes(f, "managed") && !limited(f)', model)
        self.assertIn('text(f, "type") == Some("integer")', model)
        self.assertIn('numeric(f, "ceiling")', model)
        display = (ROOT / "src/rust/crates/car-window/src/display.rs").read_text(encoding="utf-8")
        self.assertIn('matches!(m.get(k), Some(Value::Int(_) | Value::Float(_)))',
                      display.split("pub fn numeric(", 1)[1].split("\n}", 1)[0])
        self.assertIn('(number(field, "ceiling") as i64).clamp(least, max)', model)
        rows = (ROOT / "src/rust/crates/car-window/src/settings/rows.rs").read_text(encoding="utf-8")
        self.assertIn('words(v).field("settings.managed_ceiling", "n", bounds(f).most)', rows)


if __name__ == "__main__":
    unittest.main()
