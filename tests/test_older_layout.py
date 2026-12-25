"""Older Git trees keep their own source paths and the published compatibility address."""

from pathlib import Path
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts" / "build"))
from older_layout import PAIRS, new_path, old_path, revision_path

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
COMPAT = "advanced/compat/codex_compat_advanced.json"


class OlderLayoutTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        listed = subprocess.check_output(["git", "-C", str(ROOT), "ls-files", "-z"],
                                         creationflags=NO_WINDOW, timeout=60)
        cls.tracked = listed.decode("utf-8").split("\0")[:-1]

    def test_the_pairs_map_both_ways_and_name_current_locations(self):
        for old, new in PAIRS:
            with self.subTest(old=old, new=new):
                self.assertEqual(new_path(old), new)
                self.assertEqual(old_path(new), old)
                self.assertTrue((ROOT / new).exists(), new)
                self.assertTrue(any(path == new or path.startswith(new + "/") for path in self.tracked), new)
                if (ROOT / new).is_dir():
                    self.assertEqual(new_path(old + "/example"), new + "/example")
                    self.assertEqual(old_path(new + "/example"), old + "/example")
        self.assertEqual(new_path("rustnotes/example"), "rustnotes/example")
        self.assertEqual(old_path("scripts/builder/example"), "scripts/builder/example")

    def test_no_tracked_source_remains_at_its_old_location(self):
        for old, new in PAIRS:
            if old == new:
                continue
            with self.subTest(old=old):
                self.assertEqual([path for path in self.tracked
                                  if (path == old or path.startswith(old + "/"))
                                  and new_path(path) != path], [])

    def test_the_published_advanced_compatibility_file_has_one_tracked_copy(self):
        self.assertEqual([path for path in self.tracked if path.rsplit("/", 1)[-1] == COMPAT.rsplit("/", 1)[-1]],
                         [COMPAT])
        self.assertEqual(new_path(COMPAT), COMPAT)
        self.assertEqual(revision_path(ROOT, "HEAD", COMPAT), COMPAT)

    def test_the_revision_chooses_the_actual_path_for_a_file_or_tree(self):
        for old in ("build/install/install.ps1", "gui", "advanced/tests"):
            moved = new_path(old)
            for name in (old, moved):
                with self.subTest(name=name):
                    self.assertEqual(revision_path(ROOT, "v0.6.26", name), old)
                    self.assertEqual(revision_path(ROOT, "HEAD", name), moved)

    def test_missing_path_can_be_left_to_the_caller(self):
        name = "gui/nonexistent-fixture.cs"
        self.assertEqual(revision_path(ROOT, "HEAD", name, missing_ok=True), name)
        with self.assertRaisesRegex(ValueError, "expected one source location"):
            revision_path(ROOT, "HEAD", name)
