"""No word a person reads from the Rust build names a Python it does not have, but the ones docs/rust/PYWORD-AUDIT.md lists.

Maintainer 2026-12-05: "설치 프로그램 로그 같은거도 다 수정했어? 파이썬 빠지고 러스트로 바뀐거에 맞추어서".
The product uses the Rust core, the native watcher and settings windows and the
setup, link and MCP launchers; runtime\\python.exe and pythonw.exe are car-legacy's stand-ins. Seat pyword's audit
(docs/rust/PYWORD-AUDIT.md) classed every hit: (A) true as it stands, (B) unreachable in the Rust build, (C) reachable and
untrue - fixed. This scan holds the fix: a hit that is in no allow-list below, each entry with its class and why, fails.

* the catalogs: every value of the standard catalogs (src/codex_auto_resume/locales and their Rust copies in
  src/rust/crates/car-words/locales) and of the advanced ones, in every language;
* the shipped Rust crates' sentences: every string literal with a space in it, outside test code, of src/rust/crates and
  src/advanced/rust/crates (car-harness, the differential harness, ships in no archive);
* what scripts/bootstrap.ps1 prints (src/setup/rust/install.ps1's printed lines: test_installer_rust_files_line).

A word, not a file name or an identifier: a literal with no space ("pythonw.exe", "watcher-launcher.py", "python") is
a path or a key a program reads, which the port keeps byte for byte.

    PYTHONPATH="src;tests" python -m unittest test_pyword_scan
"""
from __future__ import annotations

import json
from pathlib import Path
import re
import unittest

from rustscan import product_text

ROOT = Path(__file__).resolve().parents[1]
WORD = re.compile(r"python|interpreter|bytecode|__pycache__|\bpip\b|\bPEP ?\d|\.pyw?\b|\.pyc\b", re.I)
BACKSLASH = chr(92)

# The catalog keys whose words name Python, each with its class and why (docs/rust/PYWORD-AUDIT.md).
STANDARD_KEYS = {
    "msg.python_missing": "B: said only by v0.6.26's scripts/plugin_setup.py on an old interpreter; the Rust setup "
                          "(car-bin setup.rs) has no such check",
    "msg.toast_python_returned": "B: python_choice's notice (D8, Q1 (a): registered, never raised)",
    "msg.toast_python_returned_start": "B: python_choice's notice (D8, Q1 (a): registered, never raised)",
    "msg.toast_python_returned_line": "B: python_choice's notice (D8, Q1 (a): registered, never raised)",
}
# The one key whose reference sentence (v0.6.26's, kept byte for byte in src/) names Python while the Rust build's copy does
# not (nopy, maintainer 2026-12-06 "응"): src/ is the reference and is never edited; what ships is car-words' copy, which is NOT
# allowed to name Python - a "Python" there fails the scan.
REFERENCE_ONLY_KEYS = {
    "msg.not_installed_hint": "the tag's sentence, 'no Python', kept in src/ as the reference; the Rust copy drops it (nopy)",
}
# python_choice's words (D8, Q1 (a): its definition stays, hidden and waiting, never deleted). docs/rust/PYWORD-AUDIT.md
# names what holds them back in the Rust build and what is the maintainer's.
PYTHON_CHOICE = re.compile(r"^(name\.python_choice|statement\.python_choice\.\w+|page\.python\.[\w.]+|"
                           r"page\.confirm\.python_(use|back)|page\.refused\.python_busy)$")

# Sentences in the shipped code that name Python, by file and a piece of the literal, each with its class and why.
SENTENCES = {
    ("src/rust/crates/car-deploy/src/output.rs", "\"  [x]  A watcher held the state when it was to be converted for the Python version, so that version was not put back.\""):
        "A: the frozen installer reports migration of the earlier runtime (src/setup/rust/install.ps1)",
    ("src/rust/crates/car-deploy/src/output.rs", "\"  [x]  The state could not be converted for the Python version that was installed, so that version was not put back.\""):
        "A: the frozen installer reports migration of the earlier runtime (src/setup/rust/install.ps1)",
    ("src/rust/crates/car-deploy/src/output.rs", "\"  [!]  The Python version that was installed names no version this installer can read, so the state was not converted for it.\""):
        "A: the frozen installer reports migration of the earlier runtime (src/setup/rust/install.ps1)",
    ("src/rust/crates/car-deploy/src/output.rs", "\"  [ok] The Python version that was installed here was put back as it was\""):
        "A: the frozen installer reports migration of the earlier runtime (src/setup/rust/install.ps1)",
    ("src/rust/crates/car-deploy/src/output.rs", "\"  Part of the Python version is still open in a running program, usually the window that started this update; it is removed after that program has closed, at the latest when the watcher next starts\""):
        "A: the frozen installer reports migration of the earlier runtime (src/setup/rust/install.ps1)",
    ("src/rust/crates/car-deploy/src/output.rs", "\"  [ok] The Python runtime of the version this replaced was removed\""):
        "A: the frozen installer reports migration of the earlier runtime (src/setup/rust/install.ps1)",
    ("src/rust/crates/car-deploy/src/output.rs", "\"  [x]  Setup did not complete, so the Python version that was installed is put back; read the message above.\""):
        "A: the frozen installer reports migration of the earlier runtime (src/setup/rust/install.ps1)",
    ("src/rust/crates/car-deploy/src/output.rs", "\"  [ok] Removed the Pythons chosen in the advanced edition, which this version does not use\""):
        "A: the frozen installer reports migration of the earlier runtime (src/setup/rust/install.ps1)",
    ("src/rust/crates/car-deploy/src/output.rs", "\"  A Python chosen in the advanced edition is still in use; it is removed by the next update or repair\""):
        "A: the frozen installer reports migration of the earlier runtime (src/setup/rust/install.ps1)",
    ("src/rust/crates/car-deploy/src/output.rs", "\"[ok] Bundled Python\""):
        "A: the progress reader matches a line from older installers (src/setup/rust/install.ps1)",
    ("src/rust/crates/car-bin/src/cli.rs", "its interpreter"):
        "A: the health check says it only of a sign-in value that is not the Rust host's - a Python version's, whose "
        "first word is its interpreter (autostart_missing)",
    ("src/rust/crates/car-control/src/host/system.rs", "no pythonw.exe beside {name}"):
        "A: python_launcher's refusal, reached only where a Python version's launcher stands and no host does; it is "
        "that launcher which needs pythonw.exe, and the sentence says what was looked for",
    ("src/rust/crates/car-brand/src/make_brand.rs", "scripts/build/make_brand.py"):
        "A: comments of the C# source car-brand generates (tagged Brand.cs), read by no person using the product",
    ("src/rust/crates/car-brand/src/make_brand.rs", "brand/shape.py"):
        "A: a comment of the C# source car-brand generates (tagged Brand.cs), read by no person using the product",
    ("src/advanced/rust/crates/car-adv-store/src/state/sql.rs", "Python int too large to convert to SQLite INTEGER"):
        "B: the reference's OverflowError for an integer past 64 bits, which the advanced state never holds",
    ("src/rust/crates/car-installer/src/progress.rs", "[ok] Bundled Python"):
        "A: the same milestone in the Rust setup window, which the Dashboard shows for its own runs too; matched, "
        "never shown",
    ("src/rust/crates/car-installer/src/contracts/work.rs", "[ok] Bundled Python"):
        "A: the setup window's tests, which let it hear the same line; in no program",
}
RUST_ROOTS = ("src/rust/crates", "src/advanced/rust/crates")
NOT_SHIPPED = ("car-harness",)


def catalogs() -> dict:
    """{folder: {locale: {key: value}}} of every catalog folder in the checkout."""
    found = {}
    for folder in ("src/codex_auto_resume/locales", "src/rust/crates/car-words/locales",
                   "src/advanced/src/codex_auto_resume_advanced/locales"):
        path = ROOT / folder
        if path.is_dir():
            found[folder] = {each.stem: json.loads(each.read_text(encoding="utf-8-sig"))
                             for each in sorted(path.glob("*.json"))}
    return found


def literals(text: str, rust: bool) -> list:
    """(line, literal) of every string literal of a Rust or C# source, comments skipped, raw and verbatim strings
    read whole; Rust test-only items are left out."""
    if rust:
        text = product_text(text)
    out, at, end = [], 0, len(text)
    while at < end:
        if text.startswith("//", at):
            stop = text.find("\n", at)
            at = end if stop < 0 else stop
            continue
        if text.startswith("/*", at):
            stop = text.find("*/", at)
            at = end if stop < 0 else stop + 2
            continue
        char = text[at]
        if char == "'":
            quoted = re.match(r"'(\\.|[^\\'])'", text[at:at + 12])
            if quoted:
                at += quoted.end()
                continue
        boundary = at == 0 or not (text[at - 1].isalnum() or text[at - 1] == "_")
        raw = re.match(r'r(#*)"', text[at:at + 10]) if rust and boundary else None
        if raw:
            close = text.find('"' + raw.group(1), at + len(raw.group(0)))
            if close < 0:
                break
            out.append((text.count("\n", 0, at) + 1, text[at:close + 1 + len(raw.group(1))]))
            at = close + 1 + len(raw.group(1))
            continue
        if not rust and text.startswith('@"', at):
            stop = at + 2
            while stop < end:
                if text[stop] == '"':
                    if text[stop + 1:stop + 2] == '"':
                        stop += 2
                        continue
                    break
                stop += 1
            out.append((text.count("\n", 0, at) + 1, text[at:stop + 1]))
            at = stop + 1
            continue
        if char == '"':
            stop = at + 1
            while stop < end and text[stop] != '"':
                stop += 2 if text[stop] == BACKSLASH else 1
            out.append((text.count("\n", 0, at) + 1, text[at:stop + 1]))
            at = stop + 1
            continue
        at += 1
    return out


def sentences(roots, suffix: str, rust: bool) -> list:
    """(path, line, literal) of every literal with a space in it that names a Python word."""
    found = []
    for root in roots:
        base = ROOT / root
        if not base.is_dir():
            continue
        for path in sorted(base.rglob("*" + suffix)):
            parts = path.relative_to(ROOT).parts
            if "target" in parts or "tests" in parts or "examples" in parts or any(n in parts for n in NOT_SHIPPED):
                continue
            for line, literal in literals(path.read_text(encoding="utf-8", errors="replace"), rust):
                if " " in literal and WORD.search(literal):
                    found.append((path.relative_to(ROOT).as_posix(), line, literal))
    return found


def allowed(path: str, literal: str) -> bool:
    return any(path == where and piece in literal for where, piece in SENTENCES)


class CatalogScanTests(unittest.TestCase):
    def test_no_catalog_value_names_python_but_the_listed_keys(self):
        found = []
        for folder, locales in catalogs().items():
            advanced = "advanced" in folder
            for locale, catalog in locales.items():
                for key, value in catalog.items():
                    if not isinstance(value, str) or not WORD.search(value):
                        continue
                    if advanced and PYTHON_CHOICE.match(key):
                        continue
                    if not advanced and key in STANDARD_KEYS:
                        continue
                    if folder == "src/codex_auto_resume/locales" and key in REFERENCE_ONLY_KEYS:
                        continue
                    found.append("%s/%s.json %s: %s" % (folder, locale, key, value[:120]))
        self.assertEqual(found, [])

    def test_the_fixed_statements_name_the_rust_programs_in_every_language(self):
        """crash_restart's second process is the host's own image (car-watcher api.rs child_program) and the status
        server listens in the courier, app\\bin\\codex-auto-resume.exe (car-adv courier::launch)."""
        locales = catalogs().get("src/advanced/src/codex_auto_resume_advanced/locales")
        if locales is None:
            self.skipTest("no advanced package in this checkout")
        self.assertEqual(len(locales), 22)
        for locale, catalog in locales.items():
            with self.subTest(locale):
                departs, stop = catalog["statement.crash_restart.departs"], catalog["statement.local_api_lan.stop"]
                self.assertIn("CodexAutoResume.exe", departs)
                self.assertIn("codex-auto-resume.exe", stop)
                self.assertNotIn("pythonw.exe", departs + stop)

    def test_the_rust_words_are_the_pythons_copies_but_for_the_hint_without_python(self):
        """car-words' catalogs are copies of the standard ones (tests/rustdiff/diffs_leaves_words.py) in everything but
        two kinds of key. `msg.not_installed_hint` says the same without its Python clause (nopy:
        tests/rustdiff/gen_catalogs.py NOPY, the intended entry nopy-not-installed-hint). The betas' words that car-words'
        beta.rs held are keys of both since seat catjson, so nothing else is left out (tests/test_catalog_copies.py holds
        the two equal in order too)."""
        found = catalogs()
        for locale, catalog in found["src/codex_auto_resume/locales"].items():
            with self.subTest(locale):
                copy = dict(found["src/rust/crates/car-words/locales"][locale])
                for key in REFERENCE_ONLY_KEYS:
                    self.assertNotEqual(copy.pop(key), catalog[key], "the copy still says what the tag says")
                    self.assertTrue(catalog[key])
                rest = {key: value for key, value in catalog.items() if key not in REFERENCE_ONLY_KEYS}
                self.assertEqual(rest, copy)

    def test_the_rust_hint_names_no_python_in_any_language_and_is_the_generators(self):
        """The shipped hint is held by the scan above (it is in no allow-list for car-words); here it is also the
        sentence gen_catalogs.py writes, so a hand edit and the generator cannot drift apart."""
        import importlib.util
        spec = importlib.util.spec_from_file_location("gen_catalogs_nopy", ROOT / "tests" / "rustdiff" / "gen_catalogs.py")
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        copies = catalogs()["src/rust/crates/car-words/locales"]
        self.assertEqual(sorted(module.NOPY), sorted(copies))
        for locale, catalog in copies.items():
            with self.subTest(locale):
                hint = catalog["msg.not_installed_hint"]
                self.assertIsNone(WORD.search(hint), hint)
                self.assertEqual(hint, module.NOPY[locale])

    def test_the_allow_listed_keys_are_there(self):
        english = catalogs()["src/codex_auto_resume/locales"]["en"]
        self.assertEqual(sorted(key for key in STANDARD_KEYS if key not in english), [])


class SourceScanTests(unittest.TestCase):
    def test_no_shipped_rust_sentence_names_python_but_the_listed_ones(self):
        found = ["%s:%d: %s" % hit for hit in sentences(RUST_ROOTS, ".rs", True) if not allowed(hit[0], hit[2])]
        self.assertEqual(found, [])

    def test_no_product_csharp_sources_remain(self):
        self.assertEqual(list((ROOT / "src").glob("gui/*.cs")), [])
        for directory in ("advanced/gui", "setup/window"):
            self.assertEqual(list((ROOT / "src" / directory).rglob("*.cs")), [])

    def test_every_listed_sentence_is_still_there(self):
        """An entry whose sentence is gone is taken off the list, so the list says only what is true."""
        hits = sentences(RUST_ROOTS, ".rs", True)
        for where, piece in SENTENCES:
            if not (ROOT / where).is_file():
                continue
            with self.subTest(where=where, piece=piece):
                self.assertTrue(any(path == where and piece in literal for path, _line, literal in hits))

    def test_the_watchers_launcher_names_no_interpreter_where_no_program_is_there(self):
        launcher = (ROOT / "src" / "rust" / "crates" / "car-watcher" / "src" / "launcher.rs").read_text(encoding="utf-8")
        self.assertIn('"no watcher program to start a supervised watcher with; running it here"', launcher)
        self.assertIn("there is no watcher program to start the installed copy with; not starting again", launcher)
        self.assertNotIn("pythonw", launcher)

    def test_the_health_check_names_the_hosts_program_and_home_folder_for_a_rust_sign_in_value(self):
        """`doctor`/`status` said "its interpreter is missing" of a Rust sign-in value too; for one whose program is the
        host it names the program and the home folder (car-bin cli.rs autostart_missing, its own tests run the cases)."""
        cli = (ROOT / "src" / "rust" / "crates" / "car-bin" / "src" / "cli.rs").read_text(encoding="utf-8")
        self.assertIn("fn autostart_missing(", cli)
        self.assertIn('(true, true) => "its program"', cli)
        self.assertIn('(false, true) => "its home folder"', cli)
        self.assertIn("autostart_missing(&argv, &|part| Path::new(part).exists())", cli)

    def test_the_bootstrap_prints_no_python(self):
        text = (ROOT / "scripts" / "bootstrap.ps1").read_text(encoding="utf-8")
        printed = re.findall(r"(?:^|[{;])\s*(?:Step|Ok|Warn|Fail|Write-Host|throw)\s+\(?'((?:[^']|'')*)'", text, re.M)
        self.assertGreater(len(printed), 20)
        self.assertEqual([line for line in printed if WORD.search(line)], [])


class ExtractorTests(unittest.TestCase):
    """The literal reader finds what it is written to find: a reader gone blind passes every scan."""

    def test_it_reads_plain_raw_and_verbatim_strings_and_skips_comments_and_tests(self):
        rust = 'let a = "one two"; // "not this"\nlet b = r#"three "four""#;\n#[cfg(test)]\nmod t { "five six" }\n'
        self.assertEqual([literal for _line, literal in literals(rust, True)], ['"one two"', 'r#"three "four""#'])
        csharp = 'var a = @"x ""y"" z"; /* "not" */ var c = \'"\'; var b = "p q";'
        self.assertEqual([literal for _line, literal in literals(csharp, False)], ['@"x ""y"" z"', '"p q"'])

    def test_a_planted_sentence_is_found(self):
        self.assertTrue(WORD.search('"no pythonw.exe to run it under"'))
        self.assertFalse(allowed("src/rust/crates/car-watcher/src/launcher.rs", '"no pythonw.exe to run it under"'))


if __name__ == "__main__":
    unittest.main()
