"""The Rust bridge has one more switch than the frozen reference (PR #87)."""
from __future__ import annotations

import json
from pathlib import Path
import subprocess
import textwrap
import unittest

from rustdiff import rust_settings as delta

ROOT = Path(__file__).resolve().parents[1]


class RustSettingsTests(unittest.TestCase):
    def test_old_reader_ignores_the_addition(self):
        def tagged(file):
            return subprocess.check_output(
                ["git", "show", "v0.6.29:src/rust/crates/car-policy/src/settings/" + file],
                cwd=ROOT, encoding="utf-8",
            )

        # Same reader as the one exercised by typed_round_trip_preserves_coercion_and_order.
        def coerce(text):
            return text.split("pub fn coerce(", 1)[1].split("\n}", 1)[0]

        reader = coerce(tagged("mod.rs"))
        settings = ROOT / "src/rust/crates/car-policy/src/settings"
        self.assertEqual(coerce((settings / "mod.rs").read_text("utf-8")).split("{", 1)[1].strip(),
                         "Settings::read(os, raw).into_map()")
        typed = (settings / "typed.rs").read_text("utf-8")
        body = typed.split("pub fn read(os: &dyn Os, raw: &Value) -> Self {", 1)[1].split("\n    }", 1)[0]
        self.assertEqual(textwrap.dedent(body).strip().removesuffix("Self { values }"),
                         textwrap.dedent(reader.split("{", 1)[1]).strip().removesuffix("values"))
        self.assertRegex(typed, r"pub fn into_map\(self\) -> Map \{\s*self\.values\s*\}")
        self.assertIn("for field in FIELDS", reader)
        for name, default, _, _, _ in delta.ADDITIONS:
            self.assertNotIn(name, tagged("fields.rs"))
            self.assertIs(default, False)

    def test_wire_and_saved_files_require_the_exact_change(self):
        name, default, before, kind, group = delta.ADDITIONS[0]
        row = dict(name=name, default=default, type=kind, group=group)
        prior = dict(name="notification_card", default=True, type="boolean", group="windows")
        next_row = dict(name=before, default="system", type="string", group="appearance")
        old = {"start_with_codex": False, before: "system", "recover_usage_limit": True}
        new = {"start_with_codex": False, name: default, before: "system", "recover_usage_limit": True}
        tool = dict(type=kind, description=delta.DESCRIPTION)
        first = dict(type="boolean", description="See the settings documentation.")
        tools = {"notifications": first, name: tool, before: {"type": "string"}}
        wire = lambda value: json.dumps(value).encode()
        expected = wire([old, [prior, next_row], {"notifications": first, before: {"type": "string"}}])
        actual = wire([new, [prior, row, next_row], tools])
        self.assertEqual(delta.wire(actual), expected)
        self.assertEqual(delta.project(new), old)
        self.assertEqual(delta.project([prior, row, next_row]), [prior, next_row])
        for changed in [
            [old, [prior, row, next_row], tools],
            [dict(new, **{name: True}), [prior, row, next_row], tools],
            [dict(new, **{name: 0}), [prior, row, next_row], tools],
            [dict(old, **{name: False}), [prior, row, next_row], tools],
            [new, [prior, next_row], tools],
            [new, [prior, dict(row, type="number"), next_row], tools],
            [new, [prior, dict(row, group="windows"), next_row], tools],
            [new, [prior, row, next_row], dict(tools, **{name: dict(tool, description="wrong")})],
        ]:
            with self.subTest(changed=changed):
                with self.assertRaises(AssertionError):
                    self.assertEqual(delta.wire(wire(changed)), expected)
        ordered = lambda values: json.dumps(values, indent=2, sort_keys=True).encode()
        file = dict(old, ask_after_sleep_minutes="off")
        self.assertEqual(delta.saved(ordered(dict(file, **{name: False}))), ordered(file))
        with self.assertRaises(AssertionError):
            delta.saved(ordered(file))
