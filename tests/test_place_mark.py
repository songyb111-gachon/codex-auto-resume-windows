r"""The archive says that an installation which knows it may put it in its place itself (setup-handover.json's `place`).

Every updater published so far reads four other keys of that file and starts the archive's setup program. So it does with
this key there, with a number nobody knows yet, and without it: an update from any older version is what it always was.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts" / "build"))

import legacy_bootstraps as legacy  # noqa: E402
import rust_release  # noqa: E402

VERSION = rust_release.version()
BOOTSTRAP = ROOT / "scripts" / "bootstrap.ps1"
READER = re.compile(r"(?ms)^function Read-SetupHandover \{\n.*?^\}\n")
# What the key may say: nothing at all, what this version writes, a later layout, and what is no text.
MARKS = {"none": None, "ours": "1", "later": "2", "a number": 1, "empty": "", "a list": ["1"]}
ASK = r"""
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0
$answers = @()
foreach ($case in (ConvertFrom-Json (Get-Content -LiteralPath $env:CAR_CASES -Raw -Encoding UTF8))) {
    $answers += & {
        param($case)
        Invoke-Expression (Get-Content -LiteralPath $case.script -Raw -Encoding UTF8)
        $read = Read-SetupHandover -Zip $case.archive -Version $case.version -Edition 'standard'
        $place = $null
        if ($read.PSObject.Properties.Match('Place').Count) { $place = $read.Place }
        [pscustomobject]@{ reader = $case.reader; mark = $case.mark; setup = $read.Setup; place = $place }
    } $case
}
ConvertTo-Json -InputObject @($answers) -Compress
"""


def reader(text: str) -> str | None:
    found = READER.search(text.replace("\r\n", "\n"))
    return found and found[0]


def readers() -> dict:
    """{who reads the marker so first: its Read-SetupHandover}: one of each that was ever published."""
    found = {}
    for tag in legacy.published(ROOT, VERSION):
        text = reader(legacy.lift(ROOT, tag).script.decode("utf-8-sig"))
        if text and text not in found.values():
            found[tag] = text
    return found


def asked(scripts: dict) -> dict:
    """{(who, mark): what that Read-SetupHandover answers about an archive with that mark}."""
    with tempfile.TemporaryDirectory(prefix="car-place-mark-") as work:
        cases = []
        for number, (mark, value) in enumerate(MARKS.items()):
            archive = Path(work) / ("%d.zip" % number)
            said = json.loads(rust_release.marker("standard", VERSION))
            said.pop("place", None)
            if value is not None:
                said["place"] = value
            with zipfile.ZipFile(archive, "w") as bundle:
                bundle.writestr(rust_release.MARKER, json.dumps(said))
                bundle.writestr(rust_release.SETUP, b"MZ")
            for index, (who, text) in enumerate(scripts.items()):
                script = Path(work) / ("reader-%d.ps1" % index)
                script.write_text(text, encoding="utf-8-sig")
                cases.append({"reader": who, "script": str(script), "archive": str(archive), "mark": mark,
                              "version": VERSION})
        listed = Path(work) / "cases.json"
        listed.write_text(json.dumps(cases), encoding="utf-8")
        done = subprocess.run([str(legacy.POWERSHELL), "-NoProfile", "-NonInteractive", "-Command", ASK],
                              capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=300,
                              creationflags=legacy.NO_WINDOW, env=dict(os.environ, CAR_CASES=str(listed)))
    if done.returncode:
        raise AssertionError(done.stdout + done.stderr)
    answers = json.loads(done.stdout)
    return {(answer["reader"], answer["mark"]): answer for answer in answers}


class MarkTests(unittest.TestCase):
    def test_both_editions_archives_carry_the_key(self):
        """One switch in rust_release.py writes it; without it every installation starts the setup program."""
        for edition in ("standard", "advanced"):
            self.assertEqual(json.loads(rust_release.marker(edition, VERSION))["place"], "1")

    @unittest.skipUnless(legacy.POWERSHELL.is_file(), "the published bootstraps are Windows PowerShell")
    def test_every_published_updater_still_hands_the_archive_over(self):
        try:
            scripts = readers()
        except SystemExit:
            self.skipTest("no tag in this checkout")
        self.assertGreaterEqual(len(scripts), 2, "a reader of v0.6.26 and one of v0.6.29 at least")
        for (who, mark), answer in asked(scripts).items():
            with self.subTest(who=who, mark=mark):
                self.assertEqual(answer["setup"], rust_release.SETUP)


    @unittest.skipUnless(legacy.POWERSHELL.is_file(), "the bootstrap is Windows PowerShell")
    def test_this_versions_updater_reads_it_and_no_text_is_none(self):
        """What it knows is held against the word as it stands; what is no text names no layout and refuses nothing."""
        answers = asked({"this": reader(BOOTSTRAP.read_text(encoding="utf-8-sig"))})
        self.assertEqual({mark: answer["place"] for (_who, mark), answer in answers.items()},
                         {"none": "", "ours": "1", "later": "2", "a number": "", "empty": "", "a list": ""})
        self.assertEqual({answer["setup"] for answer in answers.values()}, {rust_release.SETUP})


if __name__ == "__main__":
    unittest.main()
