"""The window's text-size audit in share 4 of tests/test_gui_v0611_access.py's TEXT_AUDIT_MODULES shares of the languages.

Every page, Settings section and dialog of the real window at Windows' text size (150% and 225%), at the smallest and the
largest display scaling and one between, in this module's languages (test_gui_v0611_access.text_audit_share(4)): nothing
cut off, and every control a person can act on asked its name - the two tests of test_gui_v0611_access.TextSizeAuditTests
over the same probe. That file audits the first share and holds the rest; one file held all 22 languages and was the
slowest of every lane (CI-SPEED-PLAN step 6).

GUI test module (it compiles the window and builds windows that are never shown): run on its own, through gui_lock.sh.
"""
from __future__ import annotations

from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

import test_gui_v0611_access as access  # noqa: E402


@unittest.skipUnless(access.CSC.is_file() and access.POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class TextSizeAuditShareTests(access.TextSizeAuditShare, unittest.TestCase):
    """The text-size audit in share 4 of the languages (text_audit_share(4))."""

    AUDITED = access.text_audit_share(4)


if __name__ == "__main__":
    unittest.main()
