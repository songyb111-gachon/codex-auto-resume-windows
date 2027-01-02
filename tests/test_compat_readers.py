"""A release without the old Python is still asked whether it takes the compatibility data on main (tests/compat_readers.py).

The commit under test is asked as the release it will be. Until v0.6.31-beta only a tag was, so a tree whose tag could not be asked was
found at its release, after every test of it had passed.
"""
from __future__ import annotations

import json
from pathlib import Path
import subprocess
import unittest

import compat_readers
import test_compat

ROOT = Path(__file__).resolve().parents[1]
FAMILY = "tests/rustdiff/diffs_leaves_domain.py"
NAMED = "tests/rustdiff/intended.json"


def at(revision):
    def shown(path):
        done = subprocess.run(["git", "-C", str(ROOT), "show", "%s:%s" % (revision, path)], capture_output=True,
                              creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        return done.stdout.decode("utf-8") if done.returncode == 0 else None
    return shown


class ReaderTests(unittest.TestCase):
    def setUp(self):
        self.files = {FAMILY: " ".join('"%s"' % name for name in compat_readers.COMPARED), NAMED: "[]"}

    def read(self):
        return compat_readers.reader("v9.9.9", self.files.get)

    def test_a_release_with_its_python_is_asked_itself(self):
        self.files[compat_readers.PACKAGE] = ""
        self.assertEqual(self.read(), "v9.9.9")

    def test_a_release_of_rust_alone_is_answered_for_by_the_python_it_was_compared_with(self):
        self.assertEqual(self.read(), "v0.6.26")
        self.files[NAMED] = json.dumps([{"id": "elsewhere", "family": "diffs_cli"}])
        self.assertEqual(self.read(), "v0.6.26")

    def test_without_the_comparison_nobody_answers_for_it(self):
        for name in compat_readers.COMPARED:
            with self.subTest(name), self.assertRaisesRegex(AssertionError, name.replace(".", r"\.")):
                whole = self.files[FAMILY]
                self.files[FAMILY] = whole.replace('"%s"' % name, "")
                try:
                    self.read()
                finally:
                    self.files[FAMILY] = whole
        for path in (FAMILY, NAMED):
            files = {name: text for name, text in self.files.items() if name != path}
            with self.subTest(path), self.assertRaisesRegex(AssertionError, "no comparison"):
                compat_readers.reader("v9.9.9", files.get)

    def test_a_reader_that_differs_on_purpose_is_not_answered_for(self):
        self.files[NAMED] = json.dumps([{"id": "a-new-rule", "family": compat_readers.FAMILY}])
        with self.assertRaisesRegex(AssertionError, "a-new-rule"):
            self.read()


@unittest.skipIf(at("v0.6.26")(compat_readers.PACKAGE) is None, "the release tags are not in this checkout")
class ThisCommitTests(unittest.TestCase):
    """What tests/test_compat.py asks of every tag, asked of the commit that is about to get one."""

    def test_the_commit_takes_the_data_as_every_release_does(self):
        version = json.loads((ROOT / ".codex-plugin" / "plugin.json").read_text(encoding="utf-8"))["version"]
        data = test_compat.BUNDLED.read_text(encoding="utf-8")
        counts = (ROOT / "src" / "codex_auto_resume" / "data" / "reported.json").read_text(encoding="utf-8")
        versions = [entry["version"] for entry in json.loads(data)["engines"]] + [test_compat.UNNAMED]
        answer = test_compat.probe_release("v" + version, {"main": data, "counts": counts}, versions, "HEAD")
        self.assertEqual((answer["standing"], answer["refused"]["main"]), ("ok", None))
        self.assertIsNotNone(answer["refused"]["counts"])
        self.assertTrue(answer["knows_checked"])
        self.assertEqual(sorted(answer["words"]["main"]), sorted(versions))


if __name__ == "__main__":
    unittest.main()
