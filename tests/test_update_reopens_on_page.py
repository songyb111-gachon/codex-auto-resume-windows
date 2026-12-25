"""v0.6.27-beta.4: the Dashboard an update or a pick opens comes up on the page the old one stood on.

beta.3's live acceptance (W5, note 12): the old Dashboard stood on Pending while its update ran; the new version's
Dashboard came up on the Overview. v0.6.26 passes no page, so an update started by v0.6.26 or older still opens on the
Overview. From this version on, the Dashboard that starts an update or *Install another version...* passes its page on,
as the word its own reopen writes (`--page=<name>`, PageArgument), on both ways the new window opens:

* the bootstrap installed it and this window opens the new one itself (OpenNewDashboard's start), and
* the release's own setup program installed it (the handover) and opens the new one as it ends: the page goes through
  the bootstrap's environment, CODEX_AUTO_RESUME_UPDATING_PAGE, which src/rust/crates/car-bin's open_dashboard checks
  against the window's pages (its Rust tests: page_word, setup_opens_the_new_dashboard_on_the_page_the_updating_one_stood_on).

Read from src/gui/*.cs through guiscan; nothing is built or started.
"""
from __future__ import annotations

from pathlib import Path
import re
import unittest

import guiscan

ROOT = Path(__file__).resolve().parents[1]
FORM = "SettingsForm"


def squeeze(text: str) -> str:
    return re.sub(r"\s+", " ", text)


class UpdateReopensOnPageTests(unittest.TestCase):
    def test_the_page_word_is_the_one_the_window_s_own_reopen_writes(self):
        body = squeeze(guiscan.member_body(FORM, "PageArgument"))
        # The reopen's own arguments for the page the window stands on, read for their page word: the standard pages
        # (PageOrder) and, through the reopen's one call of ReopenArgumentsWritten, the advanced edition's.
        self.assertIn("ReopenArguments(currentPage ?? firstPage, null,", body)
        self.assertIn('if (word.StartsWith("--page=", StringComparison.Ordinal)) return word;', body)
        self.assertIn('return null', body)
        reopen = squeeze(guiscan.member_body(FORM, "ReopenArguments"))
        self.assertIn('if (page != null && Array.IndexOf(PageOrder, page) >= 0) arguments.Add("--page=" + page);', reopen)
        self.assertIn("ReopenArgumentsWritten(page, focus, arguments);", reopen)
        # No second way to the word: the point is called by the reopen alone (test_edition_window counts its calls).
        self.assertNotIn("ReopenArgumentsWritten", body)
        self.assertNotIn('Add("--page="', body)

    def test_the_new_dashboard_this_window_opens_is_started_on_the_page(self):
        body = squeeze(guiscan.member_body(FORM, "OpenNewDashboard"))
        self.assertRegex(guiscan.whole(), r"static bool OpenNewDashboard\(string root, string page\)")
        # Asked, looked, then started (HandOver.OpenOnce, src/gui/HostApp.cs) - with the page.
        self.assertIn("return HandOver.OpenOnce(exe, root, page);", body)
        once = squeeze(guiscan.member_body("HandOver", "OpenOnce"))
        self.assertIn("OpenOnce(string exe, string directory, string arguments)", guiscan.whole())
        self.assertIn("HostApp.StartInFront(exe, arguments, directory)", once)
        self.assertIn("HandOver.OpenOnce(exe, home, null);", (ROOT / "src" / "setup" / "window" / "SetupWindow.cs").read_text(encoding="utf-8"))
        for member in ("InstallUpdate", "InstallPick"):
            with self.subTest(member=member):
                self.assertIn("OpenNewDashboard(root, PageArgument())", squeeze(guiscan.member_body(FORM, member)))
        self.assertNotRegex(guiscan.whole(), r"OpenNewDashboard\(root\)")

    def test_the_setup_program_is_told_the_page_through_the_bootstrap_s_environment(self):
        for member in ("InstallUpdate", "InstallPick"):
            with self.subTest(member=member):
                body = squeeze(guiscan.member_body(FORM, member))
                self.assertIn("updatingHere = true; UpdatingPage = PageArgument();", body)
                self.assertIn("updatingHere = false; UpdatingPage = null;", body)
        start = squeeze(guiscan.member_body(FORM, "StartBootstrap"))
        self.assertIn('info.EnvironmentVariables[UpdatingPageVariable] = updatingPage.Substring("--page=".Length)', start)
        self.assertIn("else info.EnvironmentVariables.Remove(UpdatingPageVariable)", start)

    def test_the_window_and_the_setup_program_name_the_same_variable(self):
        window = re.search(r'const string UpdatingPageVariable = "([A-Z_]+)";', guiscan.whole())
        setup = re.search(r'pub const UPDATING_PAGE: &str = "([A-Z_]+)";',
                          (ROOT / "src" / "rust" / "crates" / "car-bin" / "src" / "lib.rs").read_text(encoding="utf-8"))
        self.assertIsNotNone(window)
        self.assertIsNotNone(setup)
        self.assertEqual(window.group(1), setup.group(1))
        self.assertEqual(window.group(1), "CODEX_AUTO_RESUME_UPDATING_PAGE")


if __name__ == "__main__":
    unittest.main()
