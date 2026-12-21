"""The Rust product asks Windows for the user's preferred UI languages wherever v0.6.26 did (portfixb b6; D12).

v0.6.26's `l10n._windows_preferred()` (GetUserPreferredUILanguages, MUI_LANGUAGE_NAME) is what a language setting of
`system` follows - the continuation's text, the notices, the icon's words, the Dashboard's strings. Until portfixb the Rust
watcher handed every one of those an empty list, so a Korean Windows got English continuations (the soak's one-hour trial:
48/139 characters on Python, 51/266 on Rust). car-platform's `languages::preferred_ui_languages` is the one reader now
(`tests/rustdiff/diffs_languages.py` holds its algorithm to the tag's over stand-in answers); this holds the wiring: no
product source of the standard workspace hands a language choice an empty list, and the host's `windows_languages` is
that reader.

Integration 14 widened it to src/advanced/rust: car-adv's cards and catalogs read Windows' languages through the reader an
entry point installs (`product::install_windows_languages`, S7.3d2's seam), so each advanced entry point that makes the
plug - car-adv-bin's `codex-auto-resume.exe` and car-adv-host's `car_core.dll` - must install car-platform's reader
before it: one that skips it gives an advanced Windows English cards where v0.6.26 followed the system.
"""
from __future__ import annotations

from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
CRATES = ROOT / "src" / "rust" / "crates"
ADVANCED = ROOT / "src" / "advanced" / "rust" / "crates"
# The advanced entry points that make the plug (car-adv's product::plug), each of which installs the reader.
ENTRY_POINTS = {"car-adv-bin/src/main.rs": "fn main()", "car-adv-host/src/lib.rs": "pub fn advanced_plug("}
INSTALL = "install_windows_languages(car_platform::languages::preferred_ui_languages)"
# An empty list kept on purpose, with why: the advanced surfaces' World::bare is the world no entry point handed (the
# tests' and a process's without a watcher); the product's world (product/surfaces.rs) reads the installed reader.
KEPT_EMPTY = {"src/advanced/rust/crates/car-adv/src/surfaces.rs": 1}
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
        found, kept = [], {}
        for crate in sorted(CRATES.iterdir()) + sorted(ADVANCED.iterdir()):
            if crate.name == "car-harness" or not (crate / "src").is_dir():
                continue
            for source in sorted((crate / "src").rglob("*.rs")):
                text = re.sub(r"\s+", " ", product(source))
                name = source.relative_to(ROOT).as_posix()
                matches = [match.group(0) for match in EMPTY.finditer(text)]
                if name in KEPT_EMPTY:
                    kept[name] = len(matches)
                    continue
                found += ["%s: %s" % (name, each) for each in matches]
        self.assertEqual(found, [])
        self.assertEqual(kept, KEPT_EMPTY, "a kept empty list is gone or another came: say so in KEPT_EMPTY")

    def test_every_advanced_entry_point_installs_the_reader_before_the_plug(self):
        for entry, start in ENTRY_POINTS.items():
            with self.subTest(entry=entry):
                text = re.sub(r"\s+", " ", product(ADVANCED / entry))
                self.assertIn(start, text)
                body = text[text.index(start):]
                self.assertIn(INSTALL, body, "%s makes the plug without Windows' languages" % entry)
                self.assertIn("product::plug", body)
                self.assertLess(body.index(INSTALL), body.index("product::plug"),
                                "%s installs the reader after the plug is made" % entry)

    def test_the_advanced_cards_read_the_installed_reader(self):
        world = re.sub(r"\s+", " ", product(ADVANCED / "car-adv" / "src" / "product" / "surfaces.rs"))
        self.assertIn("windows_languages: Arc::new(super::windows_languages)", world)
        seam = product(ADVANCED / "car-adv" / "src" / "product" / "mod.rs")
        self.assertRegex(seam, r"pub fn windows_languages\(\) -> Vec<String> \{")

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
        # read as code: a comment that names the call (car-adv's seam says what it stands for) is no caller
        callers = [source.relative_to(ROOT).as_posix()
                   for source in list(CRATES.rglob("*.rs")) + list(ADVANCED.rglob("*.rs"))
                   if "target" not in source.parts and "car-harness" not in source.parts
                   and "GetUserPreferredUILanguages" in "\n".join(
                       line.split("//", 1)[0] for line in source.read_text(encoding="utf-8").splitlines())]
        self.assertEqual(callers, ["src/rust/crates/car-platform/src/languages.rs"])


if __name__ == "__main__":
    unittest.main()
