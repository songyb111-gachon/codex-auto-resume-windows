"""No test is judged by the date it runs on (the no-upkeep plan, Q3): a fixture document stays in force, whatever day it is.

Three compatibility fixtures carried a literal expiry (2027-06-01) and were asked at the real clock; the bundled data
on main expires on 2027-02-12 and test_compat's every-release probe asked about it at the real clock. From those days
every CI run on every branch would have been red, and no release could have shipped. They now carry an expiry no
clock reaches (2099), and the probe asks on the day the data was published.

This module holds that: each fixture is in force at the real clock, thirty years on, and one day before its expiry; and
no test file of tests/ or src/advanced/tests/ writes an expiry before 2060 unless it pins the clock it asks at (the files
listed in PINNED, each with the clock it pins, or writes one to be refused). A new fixture with a near expiry fails the second test, naming the line.

    PYTHONPATH="src;tests" python -m unittest test_dated_fixtures
"""
from __future__ import annotations

import calendar
import json
from pathlib import Path
import re
import sys
import time
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

from codex_auto_resume import compat  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
THIRTY_YEARS = 30 * 365 * 86400
# Files that write a near expiry and ask at a clock of their own, never the real one.
PINNED = {
    "tests/test_compat.py": "NOW = 1790000000.0 (2026-09-21), and every document_standing call passes it or a day from it",
    "tests/test_reported_isolation.py": "the evaluator's clock is a lambda returning 1790000000.0",
    "tests/wiregolden.py": "the golden's installation runs at a pinned clock (pinned_installation), 365 days on",
}
# A near expiry written to be refused, which no clock changes.
MALFORMED_ON_PURPOSE = {"src/advanced/tests/test_advanced_compat_data_dated.py": "expiry before publication, refused whole"}
EXPIRY = re.compile(r"""expires(?:_at)?["']?\s*[:=]\s*["'](\d{4})-\d\d-\d\dT""")


def parsed(document: dict) -> dict:
    return compat.validate_document(document)


def stands(document: dict, at: float) -> str:
    return compat.document_standing(parsed(document), product="0.6.20", now=at)


def fixtures() -> dict:
    """Each fixture document the compatibility tests import, by where it is made."""
    import test_compat_bootstrap
    import test_compat_io
    import test_compat_surfaces
    return {"test_compat_io.registry_document": test_compat_io.registry_document(),
            "test_compat_surfaces.a_document": test_compat_surfaces.a_document(),
            "test_compat_bootstrap.a_document": test_compat_bootstrap.a_document()}


class FixturesStayInForceTests(unittest.TestCase):
    def test_each_fixture_is_in_force_now_and_thirty_years_on(self):
        for name, document in fixtures().items():
            published = calendar.timegm(time.strptime(document["published_at"], "%Y-%m-%dT%H:%M:%SZ"))
            for label, at in (("now", time.time()), ("thirty years on", time.time() + THIRTY_YEARS)):
                with self.subTest(fixture=name, at=label):
                    self.assertGreater(at, published, "the fixture is published in the past")
                    self.assertEqual(stands(document, at), "ok")

    def test_a_fixture_with_an_expiry_in_reach_does_not_stand_and_this_test_would_say_so(self):
        """The mutation: the literal the three fixtures had is out of force a year and a half on."""
        document = dict(fixtures()["test_compat_io.registry_document"], expires_at="2027-06-01T00:00:00Z")
        self.assertEqual(stands(document, calendar.timegm((2027, 7, 1, 0, 0, 0))), "expired")


class NoNearExpiryTests(unittest.TestCase):
    def test_no_test_file_writes_an_expiry_before_2060_unless_it_pins_its_clock(self):
        found = []
        for folder in ("tests", "src/advanced/tests"):
            for path in sorted((ROOT / folder).glob("*.py")):
                name = path.relative_to(ROOT).as_posix()
                if name in PINNED or name in MALFORMED_ON_PURPOSE or name == "tests/test_dated_fixtures.py":
                    continue
                for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                    for year in EXPIRY.findall(line):
                        if int(year) < 2060:
                            found.append("%s:%d writes an expiry in %s: %s" % (name, number, year, line.strip()[:100]))
        self.assertEqual(found, [], "a fixture that expires is judged by the date it runs on: give it an expiry past "
                                    "2060, or ask at a clock the test pins and list the file in PINNED")

    def test_the_pinned_files_exist_and_still_write_a_near_expiry(self):
        """A file that no longer needs its entry takes it off the list."""
        for name in PINNED:
            with self.subTest(name):
                text = (ROOT / name).read_text(encoding="utf-8")
                self.assertTrue(any(int(year) < 2060 for year in EXPIRY.findall(text)), name)


if __name__ == "__main__":
    unittest.main()
