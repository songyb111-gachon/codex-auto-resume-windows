"""The advanced proxy's language variables (tests/rustdiff/advproxy/proxy5j2_locale.py, seat proxy5j2): each request to
advserve says the language variables the test process has now - set after advserve started included - so car-adv's
surfaces resolve a page's `system` language as the reference's `_locale` does in the test's own process. Nothing here
starts advserve.

    PYTHONPATH="src;tests" python -m unittest tests.test_rustdiff_advproxy_locale
"""
from __future__ import annotations

import importlib.util
import os
from pathlib import Path
import unittest
from unittest import mock

HERE = Path(__file__).resolve().parent / "rustdiff" / "advproxy" / "proxy5j2_locale.py"


def _module():
    spec = importlib.util.spec_from_file_location("rustdiff_advproxy_proxy5j2_locale", HERE)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class LanguageVariablesTests(unittest.TestCase):
    def test_the_variables_l10n_reads_are_said_as_the_process_has_them_now(self):
        locale = _module()
        from codex_auto_resume import l10n
        self.assertEqual(locale.NAMES[0], l10n.ENV_LANG)
        clean = {name: value for name, value in os.environ.items() if name not in locale.NAMES}
        with mock.patch.dict(os.environ, clean, clear=True):
            self.assertEqual(locale.l10n_environ(), {})
            os.environ[l10n.ENV_LANG] = "ko"
            os.environ["LANG"] = "ja_JP.UTF-8"
            self.assertEqual(locale.l10n_environ(), {"CODEX_AUTO_RESUME_LANG": "ko", "LANG": "ja_JP.UTF-8"})
            os.environ["PATH_OTHER"] = "x"
            self.assertNotIn("PATH_OTHER", locale.l10n_environ())

    def test_every_name_is_one_the_reference_s_l10n_reads(self):
        locale = _module()
        import srcscan   # the package's text read as the suite reads it (test_srcscan: never through `__file__`)
        source = "".join(srcscan.read(path) for path in srcscan.files_of("codex_auto_resume.l10n"))
        for name in locale.NAMES[1:]:
            self.assertIn('"%s"' % name, source)


if __name__ == "__main__":
    unittest.main()
