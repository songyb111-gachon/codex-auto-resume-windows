"""What a release is about to publish is scanned with Windows Defender, and nothing but "found no threats" passes
(scripts/build/defender_scan.py, issue #80, v0.6.28).

Run with a stand-in scanner - a Python program that records what it was asked and answers as the test says, in
MpCmdRun's own words (the clean answer and the error were taken from a real run; the detection's lines are by its
documented listing and no real detection was ever made here) - and a stand-in for Get-MpComputerStatus. The real Defender
is never asked, nothing is written outside a temporary folder, and no test file looks like malware.
"""
from __future__ import annotations

import contextlib
import json
import os
from pathlib import Path
import re
import sys
import tempfile
import unittest
from unittest import mock
import zipfile

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT / "scripts" / "build") not in sys.path:
    sys.path.insert(0, str(ROOT / "scripts" / "build"))

import defender_scan  # noqa: E402

VERSION = "9.9.9"
STAND_IN = r"""
import json, os, sys
from pathlib import Path
here = Path(sys.argv[0]).parent
plan = json.loads((here / "plan.json").read_text(encoding="utf-8"))
words = sys.argv[1:]
with open(here / "asked.txt", "a", encoding="utf-8") as stream:
    stream.write(json.dumps(words) + "\n")
if words[0] == "-SignatureUpdate":
    print("Signature update finished.")
    raise SystemExit(0)
path = words[words.index("-File") + 1]
if not os.path.isabs(path):
    # The service that scans has a working directory of its own (the real answer to a relative path).
    print("CmdTool: Failed with hr = 0x80508023. Check MpCmdRun.log for more information")
    raise SystemExit(2)
hit = plan.get("hit")
target = Path(path) / hit if hit and os.path.isdir(path) else None
if plan.get("take") and target:
    target.unlink()
if target and target.exists():
    print("Scan starting...\nScan finished.\nScanning %s found 1 threats.\n" % path)
    print("<===========================LIST OF DETECTED THREATS==========================>")
    print("Threat                  : Trojan:Win32/Example.A!ml\nResources               : 1 total\n"
          "    file                : %s" % target)
    raise SystemExit(plan.get("hit_code", 2))
if plan.get("error"):
    print("CmdTool: Failed with hr = 0x800106ba. Check MpCmdRun.log for more information")
    raise SystemExit(2)
if not plan.get("silent"):
    print("Scan starting...\nScan finished.\nScanning %s found no threats." % path)
"""
GOOD = {"AMServiceEnabled": True, "AntivirusEnabled": True, "AMRunningMode": "Normal", "AntivirusSignatureAge": 0,
        "AntivirusSignatureVersion": "1.1.1.1"}
CORE = "payload/app/bin/codex-auto-resume.exe"


class ScanTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory(prefix="car-scan-test-")
        self.addCleanup(folder.cleanup)
        self.work = Path(folder.name)
        self.dist = self.work / "dist"
        self.dist.mkdir()
        for edition in ("standard", "advanced"):
            with zipfile.ZipFile(self.dist / defender_scan.rust_release.archive_name(edition, VERSION), "w") as bundle:
                bundle.writestr("Install.cmd", "@echo off")
                bundle.writestr(CORE, "not a program")
            (self.dist / defender_scan.make_setup.setup_name(edition, VERSION)).write_bytes(b"not a program")
        self.said = []

    def scan(self, *statuses, **plan) -> None:
        (self.work / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
        (self.work / "scanner.py").write_text(STAND_IN, encoding="utf-8")
        answers = list(statuses) or [GOOD]
        defender_scan.check(self.dist, VERSION, scanner=[sys.executable, str(self.work / "scanner.py")],
                            status=lambda: answers.pop(0) if len(answers) > 1 else answers[0], say=self.said.append)

    def asked(self) -> list:
        path = self.work / "asked.txt"
        return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()] if path.is_file() else []

    def refused(self, *statuses, **plan) -> str:
        with self.assertRaises(defender_scan.ScanFailed) as caught:
            self.scan(*statuses, **plan)
        return str(caught.exception)

    def test_a_clean_release_passes_and_every_published_file_was_scanned_both_ways(self):
        self.scan()
        asked = self.asked()
        self.assertEqual(len(asked), 6)
        for words in asked:
            self.assertEqual((words[:4], words[5:]), (["-Scan", "-ScanType", "3", "-File"], ["-DisableRemediation"]))
        self.assertEqual({Path(words[4]).name for words in asked[:4]}, {path.name for path in self.dist.iterdir()})
        self.assertIn("unpacked: no threats in 2 files", self.said[-1])

    def test_a_relative_dist_is_handed_to_the_scanner_as_full_paths(self):
        # As both workflows call it: --dist build/dist, from the repository's root. The unpacked folders too, where the
        # temporary folder itself is a relative one.
        before = os.getcwd()
        self.addCleanup(os.chdir, before)
        os.chdir(self.work)
        self.dist, folders = Path("dist"), iter(("one", "two"))

        @contextlib.contextmanager
        def relative_folder(prefix):
            folder = next(folders)
            os.mkdir(folder)
            yield folder

        with mock.patch.object(defender_scan.tempfile, "TemporaryDirectory", relative_folder):
            self.scan()
        asked = [words[words.index("-File") + 1] for words in self.asked()]
        self.assertEqual(len(asked), 6)
        self.assertEqual([path for path in asked if not os.path.isabs(path)], [])

    def test_a_detection_fails_with_the_files_name_whatever_the_exit_code(self):
        for code in (2, 0):
            with self.subTest(code):
                why = self.refused(hit=CORE, hit_code=code)
                self.assertIn("Windows Defender names a file of this release:", why)
                self.assertIn("codex-auto-resume.exe", why)
                self.assertIn("Trojan:Win32/Example.A!ml", why)

    def test_a_file_taken_away_while_it_was_unpacked_fails_with_its_name(self):
        why = self.refused(hit=CORE, take=True)
        self.assertIn("took away", why)
        self.assertIn(CORE, why)

    def test_a_scanner_that_errs_or_does_not_say_clean_fails(self):
        self.assertIn("0x800106ba", self.refused(error=True))
        self.assertIn("did not say it is clean (exit code 0)", self.refused(silent=True))

    def test_a_scanner_that_is_off_fails_before_anything_is_scanned(self):
        for name in ("AMServiceEnabled", "AntivirusEnabled"):
            for value in (False, None):
                with self.subTest(name=name, value=value):
                    self.assertIn("is off on this machine", self.refused(dict(GOOD, **{name: value})))
        self.assertEqual(self.asked(), [])

    def test_old_signatures_are_updated_once_and_fail_where_that_brings_none(self):
        self.scan(dict(GOOD, AntivirusSignatureAge=30), GOOD)
        self.assertEqual(self.asked()[0], ["-SignatureUpdate"])
        for age in (30, 4294967295, None, True):
            with self.subTest(age):
                self.assertIn("out of date", self.refused(dict(GOOD, AntivirusSignatureAge=age)))

    def test_no_scanner_on_the_machine_fails(self):
        with mock.patch.dict("os.environ", {"ProgramData": str(self.work), "ProgramFiles": str(self.work)}):
            with self.assertRaisesRegex(defender_scan.ScanFailed, "not on this machine"):
                defender_scan.check(self.dist, VERSION, status=lambda: GOOD, say=self.said.append)
        with self.assertRaisesRegex(defender_scan.ScanFailed, "could not be started"):
            defender_scan.scan([str(self.work / "none.exe")], self.dist)

    def test_a_published_file_that_is_missing_fails(self):
        (self.dist / defender_scan.make_setup.setup_name("advanced", VERSION)).unlink()
        self.assertIn("Advanced-Setup", self.refused())
        self.assertEqual(self.asked(), [])

    def test_the_command_ends_with_1_on_a_failure(self):
        with mock.patch.object(defender_scan, "check", side_effect=defender_scan.ScanFailed("a\nb")), \
                mock.patch("builtins.print"):
            self.assertEqual(defender_scan.main(["--dist", str(self.dist), "--version", VERSION]), 1)


class WorkflowTests(unittest.TestCase):
    def text(self, name: str) -> str:
        return (ROOT / ".github" / "workflows" / name).read_text(encoding="utf-8").replace("\r\n", "\n")

    def test_the_release_scans_after_the_last_build_and_before_the_files_are_kept(self):
        text = self.text("release.yml")
        build = text[text.index("\n  build:\n"):text.index("\n  publish:\n")]
        step = build.index('run: python scripts/build/defender_scan.py --dist build/dist --version "$env:VERSION"')
        self.assertLess(build.index("scripts/build/legacy_bootstraps.py"), step)
        self.assertLess(step, build.index("actions/upload-artifact@"))
        self.assertNotIn("continue-on-error", build)

    def test_dev_runs_the_same_scan_on_the_package_job(self):
        self.assertEqual(len(re.findall(r"run: python scripts/build/defender_scan\.py --dist build/dist/rust\n", self.text("rust.yml"))), 1)


if __name__ == "__main__":
    unittest.main()
