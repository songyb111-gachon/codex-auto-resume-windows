"""Installer words, script output and native setup carrier.

The Rust flow, input, audit and run tests in car-installer exercise the pages
without a real installer. Here both installer generations must still speak
the lines the native window expects.
"""
from __future__ import annotations

import json
from pathlib import Path
import re
import struct
import tempfile
import unittest

import current_words

from codex_auto_resume import l10n
from setup_native import CRATES, ROOT, installs, milestones, source
import test_setup as setup

INSTALL_PS1 = (ROOT / "src" / "setup" / "python" / "install.ps1").read_text(encoding="utf-8")
BOOTSTRAP = (ROOT / "scripts" / "bootstrap.ps1").read_text(encoding="utf-8")
# The installer of the archive: the script, which removes, and the setup program, which installs. The window reads both as
# it reads an earlier version's own.
RUST_INSTALL_PS1 = (ROOT / "src" / "setup" / "rust" / "install.ps1").read_text(encoding="utf-8") + "\n".join(installs())


class ScriptTests(unittest.TestCase):
    def test_every_line_the_bar_reads_is_one_the_scripts_print(self):
        for table, scripts in (("Install", (INSTALL_PS1, RUST_INSTALL_PS1)),
                               ("Update", (BOOTSTRAP, INSTALL_PS1, RUST_INSTALL_PS1)),
                               ("Uninstall", (INSTALL_PS1, RUST_INSTALL_PS1))):
            for starts, _, _ in milestones(table):
                with self.subTest(table=table, line=starts):
                    said = starts[len("[ok] "):] if starts.startswith("[ok] ") else starts
                    # PowerShell doubles an apostrophe inside a single-quoted string.
                    self.assertTrue(any(said.rstrip() in script.replace("''", "'") for script in scripts), said)

    def test_each_table_moves_forward(self):
        for table in ("Install", "Update", "Uninstall"):
            with self.subTest(table):
                places = [float(at) for _, at, _ in milestones(table)]
                self.assertEqual(places, sorted(places))
                self.assertLess(places[-1], 1.0)


class CatalogTests(unittest.TestCase):
    def said(self) -> dict:
        words = CRATES / "car-words" / "locales" / "en.json"
        return {key: text for key, text in json.loads(words.read_text(encoding="utf-8")).items()
                if key.startswith("installer.")}

    def test_every_word_it_says_is_in_every_catalog_with_its_english_beside_it(self):
        english = current_words.read("en")
        said = self.said()
        self.assertGreater(len(said), 50)
        for key, fallback in said.items():
            with self.subTest(key):
                self.assertEqual(english.get(key), fallback.replace('\\"', '"'))
        for locale in l10n.LOCALES:
            # The file itself: l10n.catalog fills a missing key in with English.
            own = json.loads((current_words.DIRECTORY / ("%s.json" % locale)).read_text(encoding="utf-8"))
            with self.subTest(locale=locale):
                self.assertEqual(sorted(key for key in said if key not in own), [])

    def test_no_sentence_gives_a_word_both_of_its_endings(self):
        """The Repair page read "버전 0.6.16이(가) 이미 설치되어 있습니다" on the maintainer's PC: a Korean particle written
        both ways, because what comes before it is a value. A sentence is worded so its particle follows a word of
        its own ("0.6.16 버전이"), in every catalog - the advanced edition's too - and in the form a message takes."""
        both = re.compile(r"이\(가\)|가\(이\)|을\(를\)|를\(을\)|은\(는\)|는\(은\)|\(으\)로|와\(과\)|과\(와\)|\(이\)라|\(이\)나")
        folders = [current_words.DIRECTORY]
        advanced = ROOT / "src" / "advanced" / "src" / "codex_auto_resume_advanced" / "locales"
        if advanced.is_dir():
            folders.append(advanced)
        found = []
        for folder in folders:
            for catalog in sorted(folder.glob("*.json")):
                for key, text in json.loads(catalog.read_text(encoding="utf-8")).items():
                    if isinstance(text, str) and both.search(text):
                        found.append("%s/%s %s: %s" % (folder.parent.name, catalog.name, key, text[:80]))
        self.assertEqual(found, [])


class SourceTests(unittest.TestCase):
    def test_it_is_built_into_the_window_and_the_setup_programs_from_one_list(self):
        self.assertIn('car-installer = { path = "../car-installer" }',
                      (CRATES / "car-window" / "Cargo.toml").read_text(encoding="utf-8"))
        self.assertIn("car_installer::handover::run", source("app/opening", "window"))
        self.assertIn("car_installer::carrier::entry(", source("bin/car-setup-carrier", "setup"))

    def test_no_console_window_appears_in_the_windows_mode(self):
        self.assertIn('#![windows_subsystem = "windows"]', source("bin/car-setup-carrier", "setup"))

    @unittest.skipUnless(setup.CARGO, "the Rust toolchain is not available")
    def test_the_built_window_understands_the_installers_progress_lines(self):
        with tempfile.TemporaryDirectory() as folder:
            archive, exe = setup.build_around(setup.TEST_ENTRIES, Path(folder))
            image = exe.read_bytes()
            self.assertEqual(setup.make_setup.carried(image), archive.read_bytes())
            pe = struct.unpack_from("<I", image, 0x3C)[0]
            self.assertEqual(struct.unpack_from("<H", image, pe + 24 + 68)[0], 2)
            start, end = setup.make_setup.carried_span(image)
            program = image[:start] + image[end:]
            self.assertIn(b"CODEX_AUTO_RESUME_PROGRESS_LINES", program)
            self.assertIn(b"The watcher had ended unexpectedly before this ", program)
