"""No program says the folder it was built in.

Code a build script makes is included from cargo's own folder for it. Where such code can fail, the program keeps the
place of it, a path of that folder, unless the optimiser finds that it cannot: two builds of one source then differ
by chance. A macro's code stands where the macro is called, so made code is brought by one
(src/rust/crates/car-deploy/tests/made_code.rs proves that), and the release's audit refuses a program that says such a path.
"""
from __future__ import annotations

from pathlib import Path
import re
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / "scripts" / "build")]
import rust_edition_audit  # noqa: E402

INCLUDED = re.compile(r'include!\(concat!\(env!\("OUT_DIR"\), "/(\w+)\.rs"\)\);[ \t]*\n[ \t]*([^\n]*)')
# What is made there and holds no code: one word, and the catalogs.
DATA = {("car-deploy", "archive_names"), ("car-words", "catalogs")}


class MadeCodeTests(unittest.TestCase):
    def test_made_code_is_brought_by_a_macro(self):
        found = {}
        for workspace in ("src/rust", "src/advanced/rust"):
            for path in (ROOT / workspace / "crates").glob("*/src/**/*.rs"):
                text = path.read_text(encoding="utf-8")
                crate = path.relative_to(ROOT / workspace / "crates").parts[0]
                pieces = INCLUDED.findall(text)
                self.assertEqual(len(pieces), len(re.findall(r'env!\("OUT_DIR"\), "/\w+\.rs"', text)), path)
                for name, after in pieces:
                    found[crate, name] = after
        self.assertLessEqual(DATA, set(found))
        for (crate, name), after in found.items():
            with self.subTest(crate=crate, name=name):
                if (crate, name) not in DATA:
                    self.assertIn(after, ("%s!();" % name,))
        self.assertGreaterEqual(len(found) - len(DATA), 4)


class BuildFolderTests(unittest.TestCase):
    def said(self, data: bytes) -> list:
        return rust_edition_audit.check_build_folders({"app/bin/x.exe": data})

    def test_a_program_that_says_the_folder_of_a_build_script_is_refused(self):
        for path in (rb"D:\a\tree\build\repeat\src\rust\target\release\build\car-deploy/d6a8db935e0633ef\out/dashboard.rs",
                     rb"/build\target\release\build\car-deploy-d6a8db935e0633ef\out/purge.rs",
                     rb"/repo/src/rust/target/release/build/car-deploy-d6a8db935e0633ef/out/purge.rs"):
            with self.subTest(path=path):
                [line] = self.said(b"MZ\0\0words\0" + path + b"\0more")
                self.assertIn("app/bin/x.exe says where it was built", line)
                self.assertIn(path.decode("ascii")[-30:], line)

    def test_the_places_of_a_source_are_not_such_a_folder(self):
        for path in (rb"crates\car-deploy\src\windows.rs", rb"/build\crates\car-words\build.rs", rb"build\dist\out",
                     rb"/cargo\registry\src\index.crates.io-1949cf8c6b5b557f\libsqlite3-sys-0.40.1\build.rs"):
            with self.subTest(path=path):
                self.assertEqual(self.said(b"MZ\0" + path + b"\0"), [])

    def test_the_audit_asks_it_of_both_archives_and_their_setup_programs(self):
        text = (ROOT / "scripts" / "build" / "rust_edition_audit.py").read_text(encoding="utf-8")
        body = text[text.index("\ndef run("):text.index("\ndef main(")]
        self.assertIn('(("standard", ours), ("advanced", theirs))', body)
        self.assertIn("check_build_folders({setup.name: setup.read_bytes() for setup in setups})", body)


if __name__ == "__main__":
    unittest.main()
