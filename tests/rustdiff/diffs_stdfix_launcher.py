"""Seat stdfix: the launcher's held word against the reference (REVIEW-std N2).

* HeldWordDiff (N2): `_why_held`'s `word.replace("_", "").isalpha()` - Python's letters (categories L*), not Rust's
  Alphabetic property - through diffs_watcher_launcher's own world: a plug that names no supervisor and answers
  `supervise_held` with the word; equal launcher.log, errors.log and unsupervised.txt (the word named, or nothing).
"""
from __future__ import annotations

import json
from pathlib import Path
import subprocess
import unittest

from rustdiff import core, diffs, diffs_watcher_launcher as base, reference

ROOT = Path(__file__).resolve().parents[2]
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
RECORD: list = []

# REVIEW-std N2's cases, then the edges: each letter category, the marks and numbers Rust calls Alphabetic, underscores
# alone, the empty word, other scripts, a space, a digit.
WORDS = ["ा", "Ⅷ", "aͅb", "x_ा", "not_armed", "", "_", "__", "a_", "_a", "ǅ", "ʰ", "中文", "한글", "𝒳", "İstanbul",
         "ⅰ", "ⓐ", "ͅ", "ab\u0301", "a b", "a1", "١", "state_busy", "check_failed", "ß", "ﬁ", "\u00aa", "a\u200db",
         "ǆ_ǅ", "ᾈ", "x" * 300]


class HeldWordDiff(diffs.Base):
    lay_out = base.LauncherDiff.lay_out
    files = base.LauncherDiff.files

    def test_the_held_word_is_a_word_as_python_reads_letters(self):
        scenarios = [{"name": "held %r" % word, "script": {"answers": ["defer", "defer"], "held": word}}
                     for word in WORDS]
        work = self.profile("held").resolve()
        source = work / "watcher_launcher.py"
        shown = subprocess.run(["git", "show", "%s:scripts/watcher_launcher.py" % reference.TAG], capture_output=True,
                               cwd=str(ROOT), creationflags=NO_WINDOW)
        self.assertEqual(shown.returncode, 0, shown.stderr)
        source.write_bytes(shown.stdout)
        py = [self.lay_out(work / ("py-%d" % n), each) for n, each in enumerate(scenarios)]
        rs = [self.lay_out(work / ("rs-%d" % n), each) for n, each in enumerate(scenarios)]
        listing = work / "scenarios.json"
        listing.write_text(json.dumps(py), encoding="utf-8")
        made = reference.run(base.LAUNCHER, str(source), str(listing), profile=self.profile("reference"))
        self.assertEqual(made.returncode, 0, made.stderr[-4000:].decode("utf-8", "replace"))
        expected = json.loads(made.stdout.decode("utf-8"))
        named = 0
        with core.Harness(reference.scratch_environment(self.profile("rust"))) as harness:
            for scenario, laid_py, laid_rs, want in zip(scenarios, py, rs, expected):
                _id, line = harness.call("watcher.launcher", here=laid_rs["here"], argv=laid_rs["argv"],
                                         env=laid_rs["env"], script=laid_rs["script"])
                reply = json.loads(line.decode("utf-8"))
                self.assertTrue(reply["reply"].get("ok"), line[:600])
                got = reply["reply"]["value"]
                with self.subTest(scenario["name"]):
                    self.assertEqual(want["code"], got["code"])
                    self.assertEqual(diffs.encode(want["calls"]), diffs.encode(got["calls"]))
                    py_files = {k: v.replace(str(Path(laid_py["home"]).parent), "<CASE>") if v else v
                                for k, v in self.files(laid_py).items()}
                    rs_files = {k: v.replace(str(Path(laid_rs["home"]).parent), "<CASE>") if v else v
                                for k, v in self.files(laid_rs).items()}
                    self.assertEqual(py_files, rs_files)
                    named += bool(scenario["script"]["held"]) and "(%s)" % scenario["script"]["held"] in (
                        py_files["launcher.log"] or "")
        # The ASCII words, the letters of other scripts and the long word are named; the marks and numbers are not.
        self.assertGreaterEqual(named, 12)
        RECORD.append("stdfix N2: %d held words, %d named by both as Python's isalpha reads them"
                      % (len(WORDS), named))


if __name__ == "__main__":
    unittest.main()
