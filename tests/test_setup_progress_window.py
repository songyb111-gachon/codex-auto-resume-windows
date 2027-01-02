"""The carrier, setup window and installer agree on the handover stream."""
from __future__ import annotations

from pathlib import Path
import re
import sys
import unittest

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

from setup_native import source  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]


def _text(*parts: str) -> str:
    return ROOT.joinpath(*parts).read_text(encoding="utf-8").replace("\r\n", "\n")


class HalvesTests(unittest.TestCase):
    """The two halves name the same switch, end line and count variable, and the window program answers the switch."""

    def test_the_setup_program_and_the_window_say_the_same_switch_and_end_line(self):
        rust = _text("src", "rust", "crates", "car-place", "src", "handed.rs")
        for name, module in (("PROGRESS_SWITCH", "flow"), ("PROGRESS_END", "lines"), ("PROGRESS_LINES", "progress")):
            said = re.search(r'pub const %s: &str = "([^"]+)";' % name, rust)
            self.assertIsNotNone(said, name)
            self.assertIn('"%s"' % said.group(1), source(module))
            if name == "PROGRESS_LINES":
                self.assertIn("$env:" + said.group(1), _text("src", "setup", "rust", "install.ps1"))

    def test_the_window_program_answers_the_switch_with_the_progress_window(self):
        self.assertIn('if a == "--setup-progress"', source("start", "window"))
        self.assertIn("car_installer::handover::run", source("app/opening", "window"))
        handover = source("handover")
        self.assertIn("relay(io::stdin().lock()", handover)
        self.assertIn("String::from_utf8_lossy(&bytes)", handover)
        self.assertIn("let ended = lines::relay(stream, &mut hear);", handover)
        self.assertIn("hear(&lines::handover_line(from, to, ended));", handover)

    def test_the_setup_program_shows_the_window_while_it_installs(self):
        rust = _text("src", "rust", "crates", "car-bin", "src", "lib.rs")
        self.assertIn("let window = progress_argv(&root, &handover);", rust)
        self.assertIn("""    let code = run_handed_after(
        || {
            let replacement = handover
                .mode
                .as_deref()
                .filter(|s| matches!(*s, "another" | "update"));
            let mut answers = answers::ask(
                &root,
                install_home().as_deref(),
                replacement.is_some(),
                own.asks,
            )
            .handed()?;
            if let Some(mode) = replacement {
                answers.push((handed::UPDATE.into(), mode.into()));
            }
            Ok(answers)
        },
        &|mut environment, said| {
            let app = inside_an_app(&mut environment);""", rust)
        self.assertIn("            outside::installs(app, &call, own, said)\n        },\n", rust)


if __name__ == "__main__":
    unittest.main()
