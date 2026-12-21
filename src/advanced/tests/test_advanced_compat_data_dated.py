"""The published advanced compatibility data is judged on what it is, never on today's date (the no-upkeep plan, Q3).

test_advanced_compat_data.PublishedFileTests used to assert `expires_at > time.time()`: from 2027-02-05 every CI run on
every branch would have been red, and no release could ship. It now asks what the file is on any day (valid by the product's
own validator, expires_at after published_at, every cited record there) and reports the days left without failing.

This module is the proof that the amended test still judges the file: each case below hands the SAME test a file it must
refuse (not JSON, a foreign format, expiry not after publication, a missing key, a cited record that does not exist) and
requires it to fail, and hands it a file that expired long ago and requires it to pass. Run beside the clock: it reads
no date but the ones it writes.

    CODEX_AR_EDITION=advanced PYTHONPATH="src;src/advanced/src;tests" python -m unittest test_advanced_compat_data_dated
"""
from __future__ import annotations

import calendar
import io
import json
from pathlib import Path
import sys
import tempfile
import time
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

import test_advanced_compat_data as module  # noqa: E402
from codex_auto_resume_advanced import compatdata  # noqa: E402

TEST = "test_the_published_file_is_valid_and_cites_only_what_exists"


def outcome(data: bytes, folder: Path) -> unittest.TestResult:
    """Run the amended test of the published file against `data` instead of the repository's file."""
    target = folder / "published.json"
    target.write_bytes(data)
    stand_in = type("StandIn", (module.PublishedFileTests,), {"PUBLISHED": target})
    result = unittest.TestResult()
    keep, sys.stderr = sys.stderr, io.StringIO()          # the days-left line is the test's own, not this module's
    try:
        stand_in(TEST).run(result)
    finally:
        sys.stderr = keep
    return result


def changed(document: dict, **changes) -> bytes:
    made = dict(document)
    made.update(changes)
    return json.dumps(made).encode("utf-8")


class AmendedPublishedFileTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.original = module.PublishedFileTests.PUBLISHED.read_bytes()
        cls.document = json.loads(cls.original.decode("utf-8"))

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def failed(self, data: bytes) -> bool:
        result = outcome(data, self.folder)
        self.assertEqual(result.testsRun, 1)
        return not result.wasSuccessful()

    def test_the_repositorys_own_file_passes(self):
        self.assertFalse(self.failed(self.original))

    def test_a_file_that_expired_long_ago_still_passes(self):
        """The whole point: expiry is a label, not a failure. Expiring a day after publication, it is past by today and
        by every day after."""
        published = calendar.timegm(time.strptime(self.document["published_at"], "%Y-%m-%dT%H:%M:%SZ"))
        day_after = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(published + 86400))
        self.assertFalse(self.failed(changed(self.document, expires_at=day_after)))

    def test_every_malformed_file_still_fails(self):
        cases = {
            "not JSON": b"{ not json",
            "empty": b"",
            "a list, not a document": b"[]",
            "a foreign format": changed(self.document, format="codex-auto-resume-compat/1"),
            "a missing key": json.dumps({k: v for k, v in self.document.items() if k != "engines"}).encode("utf-8"),
            "an extra key": changed(self.document, surprise=1),
            "expiry equal to publication": changed(self.document, expires_at=self.document["published_at"]),
            "expiry before publication": changed(self.document, published_at="2027-01-01T00:00:00Z",
                                                 expires_at="2026-01-01T00:00:00Z"),
            "a time that is not a time": changed(self.document, expires_at="never"),
            "a sequence that is not a number": changed(self.document, sequence="2"),
            "a product newer than this one": changed(self.document, min_product="999.0.0"),
        }
        for name, data in cases.items():
            with self.subTest(name):
                self.assertTrue(self.failed(data), "the amended test accepted: " + name)

    def test_a_citation_of_a_record_that_does_not_exist_still_fails(self):
        document = json.loads(self.original.decode("utf-8"))
        engine = document["engines"][0]
        name = next(iter(engine["measurements"]))
        engine["measurements"][name]["evidence"] = compatdata.evidence_path("codex-cli 0.0.0-none", name)
        self.assertTrue(self.failed(json.dumps(document).encode("utf-8")))

    def test_a_verdict_the_record_does_not_say_still_fails(self):
        document = json.loads(self.original.decode("utf-8"))
        entry = next(iter(document["engines"][0]["measurements"].values()))
        entry["verdict"] = "fail" if entry["verdict"] == "pass" else "pass"
        self.assertTrue(self.failed(json.dumps(document).encode("utf-8")))


if __name__ == "__main__":
    unittest.main()
