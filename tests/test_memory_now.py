r"""v0.6.27 (the maintainer, 2026-12-16): Diagnostics shows the watcher's memory now beside its peak. A peak alone reads as if the
watcher used that much all the time.

The wire half: `memory_now` is an optional key of the `watcher` of the `dashboard` reply - there only where the Rust core read the
running watcher's own process (car-platform's `ownprocess::watcher_private_bytes`, car-control's `add_memory_now`; their tests are
src/rust/crates/car-platform/tests/memnow.rs and car-control/tests/memnow.rs), so no answer of the reference, no golden and no typed
contract carries it, and nothing else asks for it: `status` is every other reader's. The window half reads the source of the
Diagnostics page and of the snapshot's writer: the row is built hidden, shown only for a value above zero, says it in the peak's own
unit, and the peak shown is never below it. The words half holds the catalogs: `diag.memory_now` in every language, beside the
peak's, the bases marked and the Rust core's copies the same.
"""
from __future__ import annotations

import hashlib
import json
from pathlib import Path
import re
import unittest

import guiscan
from codex_auto_resume import l10n
from codex_auto_resume.control import wire

ROOT = Path(__file__).resolve().parents[1]
KEY = "diag.memory_now"
PEAK = "diag.memory_peak"
LOCALES = ROOT / "src" / "codex_auto_resume" / "locales"
RUST_LOCALES = ROOT / "src" / "rust" / "crates" / "car-words" / "locales"
BASES = ROOT / "scripts" / "build" / "l10n"
RUST = ROOT / "src" / "rust" / "crates"


def catalog(folder: Path, locale: str) -> dict:
    return json.loads((folder / ("%s.json" % locale)).read_text(encoding="utf-8"))


def locales() -> list[str]:
    return sorted(path.stem for path in LOCALES.glob("*.json"))


class WordsTests(unittest.TestCase):
    def test_every_language_has_the_word_beside_the_peaks(self):
        found = locales()
        self.assertEqual(len(found), 22)
        for locale in found:
            with self.subTest(locale):
                words = catalog(LOCALES, locale)
                self.assertTrue(words[KEY].strip())
                keys = list(words)
                self.assertEqual(keys.index(KEY), keys.index(PEAK) + 1, "right after the peak's word")
        self.assertEqual(catalog(LOCALES, "en")[KEY], "Current memory")
        self.assertEqual(catalog(LOCALES, "ko")[KEY], "현재 메모리")

    def test_no_language_says_the_peaks_word_for_it(self):
        for locale in locales():
            with self.subTest(locale):
                words = catalog(LOCALES, locale)
                self.assertNotEqual(words[KEY], words[PEAK])

    def test_the_bases_say_the_english_they_were_made_from(self):
        digest = hashlib.sha256(b"Current memory").hexdigest()[:16]
        for locale in locales():
            if locale == "en":
                continue
            with self.subTest(locale):
                basis = json.loads((BASES / ("%s.basis.json" % locale)).read_text(encoding="utf-8"))
                self.assertEqual(basis[KEY], digest)

    def test_the_rust_cores_copies_are_the_checkouts_words(self):
        for locale in locales():
            with self.subTest(locale):
                self.assertEqual(catalog(RUST_LOCALES, locale)[KEY], catalog(LOCALES, locale)[KEY])

    def test_the_shipped_loader_finds_it_in_korean(self):
        self.assertEqual(l10n.catalog("ko")[KEY], "현재 메모리")


class WindowTests(unittest.TestCase):
    def test_the_row_is_built_hidden_right_after_the_peaks(self):
        body = guiscan.member_body("SettingsForm", "DiagnosticsSteps")
        peak = body.index('diagMemory = Fact(facts, S("diag.memory_peak", "Peak memory"));')
        now = body.index('diagMemoryNow = Fact(facts, S("diag.memory_now", "Current memory"));')
        self.assertEqual(body[peak:now].count("Fact("), 1, "no row between the peak's and the new one")
        self.assertLess(now, body.index('S("diag.state_access"'))
        self.assertIn("diagMemoryNowName = (Label)facts.Controls[facts.Controls.Count - 2];", body)
        # name and value both out of the grid until the bridge says a value (a hidden row of an auto-sized grid takes no height)
        self.assertIn("diagMemoryNow.Visible = diagMemoryNowName.Visible = false;", body)
        # stretched across its column like the other values, so a longer one wraps rather than being cut off
        self.assertRegex(body, r"diagMemory, diagMemoryNow, diagStateAccess")

    def test_the_snapshot_shows_it_only_for_a_value_and_says_it_in_the_peaks_unit(self):
        body = guiscan.member_body("SettingsForm", "ApplySnapshot")
        self.assertIn('double now = Number(watcher, "memory_now");', body)
        self.assertIn("diagMemoryNow.Visible = diagMemoryNowName.Visible = now > 0;", body)
        self.assertRegex(body, r'if \(now > 0\) diagMemoryNow\.Text = S\("diag\.memory_mb", "\{n\} MB", "n",\s+Math\.Ceiling\(now /')
        # the peak is a heartbeat old: it is never shown below what the watcher holds now
        self.assertIn("peak = Math.Max(peak, now);", body)
        self.assertLess(body.index("peak = Math.Max(peak, now);"), body.index("diagMemory.Text = peak > 0"))

    def test_the_fields_are_declared_once(self):
        whole = guiscan.whole()
        self.assertEqual(len(re.findall(r"private Label diagMemoryNow, diagMemoryNowName;", whole)), 1)


class WireTests(unittest.TestCase):
    def test_no_golden_and_no_contract_carries_it(self):
        self.assertNotIn("memory_now", wire.WatcherView.__annotations__)
        for path in (ROOT / "tests" / "golden").rglob("*.json"):
            with self.subTest(path.name):
                self.assertNotIn('"memory_now"', path.read_text(encoding="utf-8"))

    def test_only_the_dashboards_read_asks_for_it(self):
        commands = (RUST / "car-control" / "src" / "commands.rs").read_text(encoding="utf-8")
        body = commands[commands.index("fn dashboard(control: &Control)"):]
        body = body[:body.index("\n}\n")]
        self.assertIn("control.add_memory_now(&mut status);", body)
        self.assertEqual(commands.count("add_memory_now"), 1, "no other command reads the watcher's process")
        status = (RUST / "car-control" / "src" / "status.rs").read_text(encoding="utf-8")
        self.assertEqual(len(re.findall(r"\bwatcher_memory\(", status)), 1)

    def test_one_read_is_one_open_one_query_and_no_timer(self):
        kernel = (RUST / "car-platform" / "src" / "ownprocess.rs").read_text(encoding="utf-8")
        start = kernel.index("pub fn private_bytes_of(")
        body = kernel[start:kernel.index("\n}\n", start)]
        self.assertEqual(body.count("win::open_process(PROCESS_QUERY_LIMITED_INFORMATION, pid)"), 1)
        self.assertEqual(body.count("memory_of(Some(handle.raw()))"), 1)
        for forbidden in ("thread::", "spawn", "sleep", "Timer", "Instant"):
            self.assertNotIn(forbidden, body)
        # the process is ours by when it was made, by what it runs and by not having ended
        for held in ("exited != 0", "WATCHER_CREATED_AFTER", "WATCHER_CREATED_BEFORE", "eq_ignore_ascii_case"):
            self.assertIn(held, body)

    def test_the_hosts_default_reads_nothing(self):
        host = (RUST / "car-control" / "src" / "host.rs").read_text(encoding="utf-8")
        self.assertRegex(host, r"fn watcher_memory\(&self, _pid: u32, _started_at: f64\) -> Option<u64> \{\s+None\s+\}")
        self.assertIn('&["CodexAutoResume.exe"]', host)
        self.assertNotIn("pythonw", host[host.index("fn watcher_memory(&self, pid"):][:400])


if __name__ == "__main__":
    unittest.main()
