"""The transaction of the last script that installed by itself, which the setup program is compared with, and who calls
the installer. All live runs use scratch PCs."""
import json
import os
from pathlib import Path
import re
import sys
import unittest

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import installer_today as today  # noqa: E402


def reference():
    return json.loads(today.DATA.read_text(encoding="utf-8"))


@unittest.skipUnless(os.name == "nt", "Windows PowerShell")
class Transaction(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.expected = reference()["routes"]
        cls.actual = today.corpus()

    def test_ordinary_first_install_and_silent_have_the_same_effect(self):
        self.assertEqual(self.actual["first"]["exit"], 0)
        self.assertEqual(self.actual["first"], self.actual["silent"])

    def test_transcripts_status_files_and_calls(self):
        self.assertEqual(self.expected.keys(), self.actual.keys())
        for route, want in self.expected.items():
            got = self.actual[route]
            with self.subTest(route=route):
                self.assertEqual(want.keys(), got.keys())
            for field in want.keys() - {"trace"}:
                with self.subTest(route=route, field=field):
                    self.assertEqual(want[field], got[field])

    def test_publication_and_retirement_order(self):
        for route, want in self.expected.items():
            with self.subTest(route=route):
                self.assertEqual(want["trace"], self.actual[route]["trace"])


class Interfaces(unittest.TestCase):
    def test_account_deletion_requires_both_answers(self):
        path = "src/rust/crates/car-installer/src/flow.rs"
        source = (today.ROOT / path).read_text(encoding="utf-8")
        condition = "self.offers_deletion() && self.answers.delete_accounts"
        self.assertIn(condition, source)
        original = today.calls(path, source)
        for word in ("self.offers_deletion()", "self.answers.delete_accounts"):
            changed = source.replace(condition, condition.replace(word, "!" + word))
            self.assertNotEqual(original, today.calls(path, changed))

    def test_working_tree_callers(self):
        self.assertEqual(reference()["tree"], today.inventory(today.current()))

    def test_published_callers(self):
        # The tags identify the entire source, including callers outside known paths.
        # Rebuild the expanded rows with inventory(historical(order)) when adding tags.
        data = reference()
        self.assertEqual(data["tags"], today.revisions())
        order = data["order"]
        self.assertCountEqual(order, [t for t in data["tags"] if re.match(r"v0\.6\.[12]\d\b", t)])
        for tag in order:
            paths = {row["path"] for row in data["published"] if covers(row, tag, order)}
            with self.subTest(tag=tag):
                self.assertIn("scripts/bootstrap.ps1", paths)
                for name in ("Install.cmd", "Uninstall.cmd", "install.ps1"):
                    self.assertTrue(any(p.endswith("/" + name) for p in paths), name)
        # Read the last positional caller directly as a cross-check on the batch extraction.
        path = "scripts/bootstrap.ps1"
        old = today.git("show", "v0.6.10:" + path).decode("utf-8-sig")
        rows = [row["source"] for row in data["published"]
                if row["path"] == path and covers(row, "v0.6.10", order)]
        self.assertEqual(rows, [today.calls(path, old)])

    def test_matrix_covers_the_reader_boundaries_and_caller_variants(self):
        data = reference()
        self.assertEqual(fixtures(), data["fixtures"])
        self.assertLessEqual(data["fixtures"].keys(), data["tags"].keys())
        for row in data["published"]:
            with self.subTest(path=row["path"], versions=row["versions"]):
                self.assertTrue(any(covers(row, t, data["order"]) for t in data["fixtures"] if t in data["order"]))


def covers(row, tag, order):
    for span in row["versions"]:
        ends = span.split("..")
        if order.index(ends[0]) <= order.index(tag) <= order.index(ends[-1]):
            return True
    return False


def fixtures():
    """Representatives for expensive transaction runs, in addition to all §8.4 reader and origin checks."""
    result = {
        "v0.6.8": "Oldest installed origin in the matrix, state 3.",
        "v0.6.10-alpha": "Original install/ archive paths.",
        "v0.6.10": "Last positional -SkipStartup under build/install.",
        "v0.6.11-beta.2": "One-file setup and the second advanced reader.",
        "v0.6.16": "Retained uninstaller, GUI choices and --watcher-was-stopped.",
        "v0.6.17": "Advanced state mark.",
        "v0.6.22-beta": "First saved-account choice.",
        "v0.6.23": "Direct bootstrap with the saved-account option and the older Python relay.",
        "v0.6.26": "Python reference and setup handover.",
        "v0.6.27-alpha": "First Rust payload and legacy forwarding.",
        "v0.6.27-beta.3": "Shared PowerShell argument builder, before the logged handover changed.",
        "v0.6.27": "First stable Rust release.",
        "v0.6.29-beta.2": "Pre-move paths with the answers probe and archive verifier.",
        "v0.6.29-beta.3": "Moved sources under src/setup.",
        "v0.6.29-beta.4": "Native installer window.",
        "v0.6.29": "Last published origin.",
    }
    source = today.SCRIPT.read_text(encoding="utf-8")
    for table in ("StateSchemaSince", "AdvancedStateSince"):
        body = source.split("$" + table + " = ", 1)[1].split("\n$", 1)[0]
        for version, schema in re.findall(r"@\('([^']+)', (\d+)\)", body):
            if version != "0.6.0":
                key = "v" + version
                result[key] = (result.get(key, "") + f" {table} = {schema}.").strip()
    return result
