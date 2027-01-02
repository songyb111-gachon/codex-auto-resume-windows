r"""A reinstall of the advanced edition over the data an advanced installation kept says its features come back as they
were left (v0.6.27-beta.6; in beta.2: the Options page said
"each feature starts off" while the reinstall rightly kept all 20 armed and kept-on choices).

The installation keeps the advanced choices of a home with no program in it where config\advanced is there
and the uninstall's note config\edition-left.txt says `advanced` (K2, amended 2026-10-18); otherwise every advanced
feature starts off. The Python version's installer and the native carrier read the same two records; that the
installation itself follows them is run in car-deploy
(`a_home_without_a_program_keeps_its_advanced_choices_only_where_that_edition_left_them`).
"""
from __future__ import annotations

from pathlib import Path
import sys
import unittest

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

from setup_native import source  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]


class SameRuleTests(unittest.TestCase):
    """The window's rule is the installation's: the same two records, the same word, compared with case."""

    def test_both_installers_keep_the_choices_on_the_same_two_records(self):
        text = (ROOT / "src/setup/python/install.ps1").read_text(encoding="utf-8")
        self.assertIn("$advancedLeft = Test-Path -LiteralPath (Join-Path (Join-Path $InstallHome 'config') 'advanced')", text)
        self.assertIn("$leftFile = Join-Path (Join-Path $InstallHome 'config') 'edition-left.txt'", text)
        self.assertIn("-and $advancedLeft -and $leftBy -cne 'advanced'", text)
        inspect = source("forward/inspect", "deploy")
        self.assertIn("|| store.previous_edition() == Some(Edition::Advanced);", inspect)
        self.assertIn("target.edition == Edition::Advanced && inv.settings && returning", inspect)
        self.assertIn(r'pub const EDITION: &str = r"config\edition-left.txt";', source("records/left", "deploy"))

    def test_the_window_reads_the_same_file_and_word(self):
        look = source("look")
        self.assertIn('config.join("advanced").exists()', look)
        self.assertIn('small(&config.join("edition-left.txt")).as_deref()', look)
        self.assertIn('self.choices_left = advanced_state && note(edition).as_deref() == Some("advanced");',
                      source("flow"))
