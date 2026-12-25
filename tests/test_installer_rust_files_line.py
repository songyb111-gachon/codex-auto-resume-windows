"""The Rust installer's line after the copy names no Python, the setup window's bar moves on it as on the line an earlier
version's own installer prints there, and the install motion's scripted run is what the Rust installer prints.

Maintainer 2026-12-05: "설치 프로그램 로그 같은거도 다 수정했어? 파이썬 빠지고 러스트로 바뀐거에 맞추어서" and "apng 설치 장면에
파이썬 언급이 있길래". From v0.6.27 no Python is installed: src/setup/rust/install.ps1 printed "[ok] Bundled Python is
not needed any more: runtime\\ keeps only the two stand-ins earlier versions start" on every install and update, and the
install motion (scripts/build/motion/install-scenes.json, update-preview-scenes.json) showed "[ok] Bundled Python 3.14 (no system
Python needed)" over 333 files. The line is "[ok] The program files are in place" now; src/gui/InstallerFlow.cs keeps the
"[ok] Bundled Python" milestones (an earlier version's own installer, run through Install another version..., still
prints them) and reads the new line at the same place and step. Seat pyword, rust/PYWORD-AUDIT.md.

    PYTHONPATH="src;tests" python -m unittest test_installer_rust_files_line
"""
from __future__ import annotations

import json
from pathlib import Path
import re
import shutil
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT / "scripts" / "build") not in sys.path:
    sys.path.insert(0, str(ROOT / "scripts" / "build"))

RUST_PS1 = (ROOT / "src" / "setup" / "rust" / "install.ps1").read_text(encoding="utf-8")
FLOW = (ROOT / "src" / "gui" / "InstallerFlow.cs").read_text(encoding="utf-8")
MOTION = ROOT / "scripts" / "build" / "motion"
LINE = "The program files are in place"
OLD = "[ok] Bundled Python"
SCENES = ("install-scenes.json", "update-preview-scenes.json")
PYTHON = re.compile(r"python|interpreter", re.I)
# What a person reads from the Rust installer, by its own printers: Step, Ok, Warn, Fail and Write-Host with a literal.
PRINTED = re.compile(r"(?:^|[{;])\s*(?:Step|Ok|Warn|Fail|Write-Host)\s+\(?'((?:[^']|'')*)'", re.M)
# The printed lines that name Python and are true of the Rust build (class A of docs/rust/PYWORD-AUDIT.md): each is about a
# Python version that was installed here before - a migration from it put back where the new setup did not complete -
# or about the Pythons a person chose in the advanced edition of such a version, which this version removes.
TRUE_OF_A_PYTHON_VERSION = {
    "The new version's watcher did not stop within a minute, so the Python version was not put back.",
    "       It was asked to stop, and was not stopped any other way. Putting the Python version back under it",
    "A watcher held the state when it was to be converted for the Python version, so that version was not put back.",
    "The state could not be converted for the Python version that was installed, so that version was not put back.",
    "The Python version that was installed names no version this installer can read, so the state was not converted "
    "for it.",
    "The Python version that was installed could not be put back:",
    "The Python version that was installed here was put back as it was",
    "Part of the Python version is still open in a running program, usually the window that started this update; it is removed after that program has closed, at the latest when the watcher next starts",
    "The Python runtime of the version this replaced was removed",
    "Setup did not complete, so the Python version that was installed is put back; read the message above.",
    "The update stopped before its setup ran, so the Python version that was installed is put back.",
    "Removed the Pythons chosen in the advanced edition, which this version does not use",
    "A Python chosen in the advanced edition is still in use; it is removed by the next update or repair",
}


def milestones(table: str) -> list:
    body = FLOW[FLOW.index("Milestone[] %s =" % table):]
    body = body[:body.index("};")]
    return [(starts, float(at), step) for starts, at, step in
            re.findall(r'new Milestone\("([^"]+)", ([0-9.]+), "([a-z_]+)"\)', body)]


def advance(table: str, line: str, at: float, step: str) -> tuple:
    """InstallerProgress.Advance, in Python: forward only, on the first milestone the line starts with."""
    said = line.strip()
    for starts, place, named in milestones(table):
        if said.startswith(starts):
            return (place, named) if place > at else (at, step)
    return at, step


def printed() -> list:
    return [text.replace("''", "'") for text in PRINTED.findall(RUST_PS1)]


class RustInstallerLineTests(unittest.TestCase):
    def test_the_line_after_the_copy_is_the_program_files_and_names_no_python(self):
        copy = RUST_PS1.index("Step 'Copying the program files into place'")
        plugin = RUST_PS1.index("Step 'Registering the Codex plugin'", copy)
        between = [text for text in PRINTED.findall(RUST_PS1[copy:plugin])]
        self.assertIn(LINE, between)
        self.assertIn("Ok '%s'" % LINE, RUST_PS1[copy:plugin])
        self.assertEqual([text for text in between if PYTHON.search(text)], [])
        self.assertNotIn("Bundled Python", RUST_PS1.replace("[ok] Bundled Python", ""))

    def test_every_line_it_prints_that_names_python_is_about_a_python_version_that_was_installed(self):
        named = sorted(text for text in printed() if PYTHON.search(text))
        self.assertEqual(sorted(set(named) - TRUE_OF_A_PYTHON_VERSION), [])

    def test_the_allow_list_names_only_lines_it_still_prints(self):
        self.assertEqual(sorted(TRUE_OF_A_PYTHON_VERSION - set(printed())), [])

    def test_a_migrations_held_leftover_is_said_to_go_once_its_holder_has_closed(self):
        """The first beta's live acceptance (finding 3, plans/v0627-rust/ACC-BETA-FINDINGS.md): every in-app migration
        printed that part of the Python version "is removed by the next update or repair", but what holds it is the
        waiting earlier Dashboard, and the new Dashboard's sweep (car-watcher setaside.rs) or the watcher's next start
        removes it within minutes of that window closing - the line says so, and promises no later update."""
        body = re.search(r"^function Complete-Migration \{.*?^\}\r?$", RUST_PS1, re.M | re.S).group(0)
        self.assertNotIn("next update or repair", body)
        self.assertIn("removed after that program has closed", body)


class MilestoneTests(unittest.TestCase):
    def test_both_tables_move_on_the_new_line_and_on_the_old_one_alike(self):
        for table, place in (("Installing", 0.60), ("Updating", 0.65)):
            copied, _ = advance(table, "  Copying the program files into place", 0.0, "starting")
            with self.subTest(table):
                new = advance(table, "  [ok] %s" % LINE, copied, "files")
                old = advance(table, "  [ok] Bundled Python 3.13 (no system Python needed)", copied, "files")
                self.assertEqual(new, (place, "plugin"))
                self.assertEqual(old, (place, "plugin"))
                # Either line read first, the other moves nothing: one step, one place.
                self.assertEqual(advance(table, "  [ok] %s" % LINE, *old), old)
                self.assertEqual(advance(table, "  Registering the Codex plugin", *new)[1], "plugin")

    def test_the_old_milestone_stays_for_an_earlier_versions_installer(self):
        for table in ("Installing", "Updating"):
            with self.subTest(table):
                starts = [each for each, _place, _step in milestones(table)]
                self.assertIn(OLD, starts)
                self.assertIn("[ok] " + LINE, starts)
                self.assertEqual(starts.index("[ok] " + LINE), starts.index(OLD) + 1)


class MotionScriptTests(unittest.TestCase):
    """scripts/build/motion's installer plans (generator inputs; the pictures are the main session's)."""

    def plans(self) -> dict:
        """The installer plans and the scenes they read their events from."""
        found = {}
        for path in sorted(MOTION.glob("*.json")):
            plan = json.loads(path.read_text(encoding="utf-8"))
            if isinstance(plan, dict) and (plan.get("kind") == "installer" or path.name in SCENES):
                found[path.name] = plan
        return found

    def test_no_scripted_line_or_value_names_python(self):
        for name, plan in self.plans().items():
            with self.subTest(name):
                self.assertNotIn("python", json.dumps(plan.get("values") or {}).lower())
                lines = [event["line"] for event in plan.get("events") or [] if "line" in event]
                self.assertEqual([line for line in lines if PYTHON.search(line)], [])

    def test_the_scripted_runs_say_the_new_line_where_the_installer_does(self):
        for name in ("install-scenes.json", "update-preview-scenes.json"):
            lines = [event["line"].strip() for event in self.plans()[name]["events"] if "line" in event]
            with self.subTest(name):
                at = lines.index("[ok] " + LINE)
                self.assertTrue(lines[at - 1].startswith("progress: files "), lines[at - 1])
                self.assertEqual(lines[at + 1], "Registering the Codex plugin")

    def test_the_files_count_is_the_rust_payloads_own(self):
        """The copy counts every file of the payload's app\\ and runtime\\ (install.ps1, Get-PayloadTree): the standard
        archive's as scripts/build/rust_release.py stages them - its app tree (collect_app), the programs it puts in app\\bin
        and app\\mcp and car-legacy's two in runtime\\."""
        import rust_release
        folder = Path(tempfile.mkdtemp(prefix="car-pyword-stage-"))
        try:
            rust_release.collect_app(folder, "standard", rust_release.version())
            app = sum(1 for path in (folder / "payload" / "app").rglob("*") if path.is_file())
        finally:
            shutil.rmtree(folder, ignore_errors=True)
        programs = (len(rust_release.EDITION_BINARIES) + len(rust_release.LINK_BINARIES) + 2  # the host, the MCP launcher
                    + len(rust_release.LEGACY_BINARIES))
        total = app + programs
        for name in ("install-scenes.json", "update-preview-scenes.json"):
            counts = [re.fullmatch(r"progress: files (\d+)/(\d+)", event["line"].strip())
                      for event in self.plans()[name]["events"] if "line" in event]
            totals = {int(found.group(2)) for found in counts if found}
            with self.subTest(name):
                self.assertEqual(totals, {total}, "the standard Rust payload has %d files" % total)


if __name__ == "__main__":
    unittest.main()
