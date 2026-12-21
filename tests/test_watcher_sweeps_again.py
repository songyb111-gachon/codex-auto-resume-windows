r"""The watcher's start sweep looks again at what an installer set aside (v0.6.27-beta.6, seat setupfive; the beta.2 live
acceptance's second round, note 1: after a Repair, app.old-<stamp> stayed about 7 minutes with nothing holding it).

Why it stayed: install.ps1 deletes the trees it moved aside right after its copy, and a program file still held at that
moment keeps its folder (only bin\codex-auto-resume.exe was left). Two sweeps take such a folder later: the watcher's at
its start, and the Dashboard bridge's (sweep_soon, 3 s to 10 min). The watcher a Repair starts runs its sweep while the
installer still holds the install lock, so that gate is closed and it never looked again; with "Open the Dashboard"
unticked no bridge ran, and the folder waited for the next installer run (W3's uninstall). The watcher now looks again as
the bridge does where its first look left anything (src/rust/crates/car-watcher setaside::look_again, whose own test is
the_watchers_sweep_looks_again_once_the_installer_that_started_it_has_ended); nothing is ever ended to free a folder.
"""
from __future__ import annotations

from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
APP = ROOT / "src" / "rust" / "crates" / "car-watcher" / "src" / "app.rs"
SETASIDE = ROOT / "src" / "rust" / "crates" / "car-watcher" / "src" / "setaside.rs"


def function(text: str, signature: str) -> str:
    start = text.index(signature)
    indent = text.rfind("\n", 0, start) + 1
    pad = text[indent:start]
    end = text.index("\n" + pad + "}", start)
    return text[start:end]


class LooksAgainTests(unittest.TestCase):
    def test_the_watchers_start_sweep_looks_again_after_its_first_look(self):
        body = function(APP.read_text(encoding="utf-8"), "fn sweep_set_aside(&mut self) -> Res<()> {")
        self.assertIn("crate::setaside::sweep_at_start(&self.paths, Some(&log))", body)
        start = function(SETASIDE.read_text(encoding="utf-8"), "pub fn sweep_at_start(")
        first = start.index("let swept = sweep(paths, log, &ThisMachine);")
        again = start.index("look_again(paths.clone(), ThisMachine,")
        self.assertLess(first, again)
        self.assertIn("std::thread::sleep", start[again:])
        self.assertTrue(start.rstrip().endswith("swept"), "the answer is the first look's")

    def test_looking_again_is_the_bridges_sweep_and_ends_nothing(self):
        text = SETASIDE.read_text(encoding="utf-8")
        body = function(text, "pub fn look_again<")
        self.assertIn("if candidates(&paths.home).is_empty() {", body)
        self.assertIn("sweep_soon(paths, machine, wait)", body)
        code = "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("//"))
        self.assertIsNone(re.search(r"\.kill\(|TerminateProcess|taskkill", code))


if __name__ == "__main__":
    unittest.main()
