"""The Rust product asks Windows for the user's preferred UI languages wherever v0.6.26 did (portfixb b6; D12).

v0.6.26's `l10n._windows_preferred()` (GetUserPreferredUILanguages, MUI_LANGUAGE_NAME) is what a language setting of
`system` follows - the continuation's text, the notices, the icon's words, the Dashboard's strings. Until portfixb the Rust
watcher handed every one of those an empty list, so a Korean Windows got English continuations (the soak's one-hour trial:
48/139 characters on Python, 51/266 on Rust). car-platform's `languages::preferred_ui_languages` is the one reader now
(`tests/rustdiff/diffs_languages.py` holds its algorithm to the tag's over stand-in answers); this holds the wiring: no
product source of the standard workspace hands a language choice an empty list, and the host's `windows_languages` is
that reader.
"""
from __future__ import annotations

from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
CRATES = ROOT / "rust" / "crates"
EMPTY = re.compile(r"windows_languages:\s*(Box|Arc)::new\(Vec::new\)|interface::language\([^;]*&Vec::new\)|"
                   r"l10n::(resolve|from_system|set_preference|preferred_languages)\([^;]*&Vec::new\)")
READER = "car_platform::languages::preferred_ui_languages"


def product(path: Path) -> str:
    lines = path.read_text(encoding="utf-8").splitlines()
    for index, line in enumerate(lines):
        if line.strip() == "#[cfg(test)]":
            following = next((each.strip() for each in lines[index + 1:] if each.strip()), "")
            if following.startswith(("mod ", "pub mod ")):
                return "\n".join(lines[:index])
    return "\n".join(lines)


class WindowsLanguagesTests(unittest.TestCase):
    def test_no_language_choice_is_handed_an_empty_list(self):
        found = []
        for crate in sorted(CRATES.iterdir()):
            if crate.name == "car-harness" or not (crate / "src").is_dir():
                continue
            for source in sorted((crate / "src").rglob("*.rs")):
                text = re.sub(r"\s+", " ", product(source))
                found += ["%s: %s" % (source.relative_to(ROOT).as_posix(), match.group(0))
                          for match in EMPTY.finditer(text)]
        self.assertEqual(found, [])

    def test_the_host_and_the_engine_ask_windows(self):
        host = product(CRATES / "car-control" / "src" / "host.rs")
        body = re.search(r"fn windows_languages\(&self\) -> Vec<String> \{(.*?)\n    \}", host, re.S)
        self.assertIsNotNone(body)
        self.assertIn(READER + "()", body.group(1))
        maker = product(CRATES / "car-watcher" / "src" / "join" / "maker.rs")
        self.assertIn("windows_languages: Box::new(%s)" % READER, re.sub(r"\s+", " ", maker))

    def test_the_reader_is_the_one_call_of_windows(self):
        reader = (CRATES / "car-platform" / "src" / "languages.rs").read_text(encoding="utf-8")
        self.assertIn("GetUserPreferredUILanguages(MUI_LANGUAGE_NAME", reader)
        self.assertIn("pub const MUI_LANGUAGE_NAME: u32 = 0x8;", reader)
        callers = [source.relative_to(ROOT).as_posix() for source in CRATES.rglob("*.rs")
                   if "target" not in source.parts and "car-harness" not in source.parts
                   and "GetUserPreferredUILanguages" in source.read_text(encoding="utf-8")]
        self.assertEqual(callers, ["rust/crates/car-platform/src/languages.rs"])


if __name__ == "__main__":
    unittest.main()
