"""Seat stdfix: the watcher host's own files against the reference (REVIEW-std F1, F2).

* HostLogDiff (F1): the surfaces' log line, as HostMain.Main wires it (HostMain.MakeSurfaces: no test-supplied Log), goes
  through the core's `log` action into the scratch home's logs\\auto-resume.log; each record is byte for byte the record the
  tag's own logger writes for the same text (`logbook.setup_logging(...).info(text)`, what runtime/app.py:644 hands the
  icon as `log=self.logger.info`), the time stamp aside: the format, UTF-8, CRLF, a line break inside the text written
  CRLF too, and a text with a lone surrogate written nowhere (the reference's handler cannot encode it). A line logged
  before car_start answered goes to launcher.log, as HostMain.Note writes it.
* HostNoteDiff (F2): HostMain.Note and HostMain.Complain against the tag's scripts/watcher_launcher.py `_note` and
  `_complain` on the same starting files: launcher.log and errors.log byte for byte (the time stamps aside).

The host is tests/rustdiff/HostShellProbe.cs compiled with src/gui/host.sources (`-main:CodexAutoResume.HostShellProbe`); the
core is the standard workspace's release car_core.dll (run.py --build makes it). No surface is started and show_tray is
off: nothing is drawn. Every run has scratch homes only, the engine's path missing, CAR_NO_REAL_ENGINE and
CAR_NO_POWER_ACTION set.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import unittest

from rustdiff import core, diffs, reference

ROOT = Path(__file__).resolve().parents[2]
CSC = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET" / "Framework64" / "v4.0.30319" / "csc.exe"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
PROBE = Path(__file__).resolve().parent / "HostShellProbe.cs"
STAMP = re.compile(rb"\[\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\] ")
RECORD: list = []


def host_sources() -> list:
    names = []
    for line in (ROOT / "src" / "gui" / "host.sources").read_text(encoding="utf-8").splitlines():
        line = line.split("#", 1)[0].strip()
        if line and not line.startswith("["):
            names.append(str(ROOT / line))
    return names


def build_probe(folder: Path) -> Path:
    """The probe, compiled as make_gui.ps1 compiles the host, beside nothing yet."""
    exe = folder / "CodexAutoResume.exe"
    done = subprocess.run([str(CSC), "-nologo", "-target:exe", "-platform:x64", "-optimize+", "-reference:System.dll",
                           "-reference:System.Drawing.dll", "-main:CodexAutoResume.HostShellProbe", "-out:" + str(exe),
                           *host_sources(), str(PROBE)],
                          capture_output=True, encoding="locale", errors="replace", creationflags=NO_WINDOW)
    if done.returncode != 0:
        raise AssertionError(done.stdout + done.stderr)
    return exe


def core_dll() -> Path:
    return core.target_dir() / "release" / "car_core.dll"


def masked(data: bytes) -> bytes:
    return STAMP.sub(b"[T] ", data)


def read(path: Path) -> bytes | None:
    return path.read_bytes() if path.is_file() else None


@unittest.skipUnless(CSC.is_file(), "needs the in-box C# compiler")
class HostCase(diffs.Base):
    @classmethod
    def setUpClass(cls):
        super().setUpClass()
        if not core_dll().is_file():
            raise AssertionError("not built: %s (run.py --build)" % core_dll())

    def probe(self, name: str) -> Path:
        folder = self.profile(name) / "built"
        folder.mkdir()
        return build_probe(folder)

    def run_probe(self, exe: Path, *argv, profile: Path, seconds: float = 300) -> None:
        environment = reference.scratch_environment(profile)
        environment.update(LANG="en_US.UTF-8", CAR_NO_REAL_ENGINE="1", CAR_NO_POWER_ACTION="1")
        for name in ("CODEX_AUTO_RESUME_HOME", "CODEX_AUTO_RESUME_RELAUNCHED", "CODEX_AUTO_RESUME_AFTER_STOP",
                     "LC_ALL", "LC_MESSAGES", "LANGUAGE"):
            environment.pop(name, None)
        done = subprocess.run([str(exe), *map(str, argv)], capture_output=True, env=environment, cwd=str(profile),
                              creationflags=NO_WINDOW, timeout=seconds, stdin=subprocess.DEVNULL)
        self.assertEqual(done.returncode, 0, done.stderr.decode("utf-8", "replace")[-4000:])


REFERENCE_LOG = r'''
import json, sys
from pathlib import Path
from codex_auto_resume.logbook import setup_logging
logger = setup_logging(Path(sys.argv[1]))
for text in json.loads(Path(sys.argv[2]).read_text(encoding="utf-8")):
    logger.info(text)
'''

DURING = ["tray unavailable (OSError)", "notification card failed (ValueError)",
          "tray popup toggle failed (오류) é ✓ 𝒳 ا", "a %s and %(name)s and %d stay as they are", "",
          "two\nlines", "a lone\rreturn", "tabs\tand\x0bvertical\x0cfeed", "dropped \ud800 here",
          "a line past the next \u2028 separator", "  spaces around  "]
SENTINEL = "stdfix sentinel: the last line"


class HostLogDiff(HostCase):
    def test_the_surfaces_log_reaches_the_watchers_log_as_the_reference_writes_it(self):
        work = self.profile("log")
        exe = self.probe("probe")
        home = work / "install home"
        bin_ = home / "app" / "bin"
        bin_.mkdir(parents=True)
        shutil.copyfile(exe, bin_ / exe.name)
        shutil.copyfile(core_dll(), bin_ / "car_core.dll")
        (home / "config").mkdir()
        (home / "config" / "settings.json").write_text(json.dumps({"show_tray": False}), encoding="utf-8")
        (home / "runtime.json").write_text(json.dumps({"home": str(home)}), encoding="utf-8")
        job = work / "job.json"
        job.write_text(json.dumps({"before": ["before start"], "during": DURING, "sentinel": SENTINEL}),
                       encoding="utf-8")
        self.run_probe(bin_ / exe.name, "log", home, job, profile=work)
        got = masked(read(home / "logs" / "auto-resume.log") or b"")

        texts = work / "texts.json"
        texts.write_text(json.dumps(DURING + [SENTINEL]), encoding="utf-8")
        expected_log = self.profile("reference") / "auto-resume.log"
        made = reference.run(REFERENCE_LOG, str(expected_log), str(texts), profile=self.profile("reference-profile"))
        self.assertEqual(made.returncode, 0, made.stderr[-4000:].decode("utf-8", "replace"))
        want = masked(expected_log.read_bytes())
        # The reference's records, one per text it could write, in order, each found whole in the host's log.
        records = re.split(rb"(?=\[T\] )", want)
        records = [record for record in records if record]
        self.assertEqual(len(records), len(DURING))  # the lone surrogate's record is written nowhere
        at = got.index(b"watcher started (pid")
        for record in records:
            found = got.find(record, at)
            self.assertNotEqual(found, -1, "not in the host's log: %r\n%r" % (record, got[-3000:]))
            self.assertEqual(got[found - 2:found], b"\r\n")
            at = found + len(record)
        self.assertNotIn(b"dropped ", got)
        launcher = masked(read(home / "logs" / "launcher.log") or b"")
        self.assertNotIn(b"dropped ", launcher)
        # Before car_start answered, the core had no watcher: the line is noted in launcher.log as HostMain.Note notes.
        self.assertIn(b"[T] watcher host: before start", launcher)
        self.assertNotIn(b"before start", got)
        RECORD.append("stdfix F1: %d log records through HostMain.MakeSurfaces equal to the reference's logger" % len(records))



REFERENCE_NOTE = r"""
import importlib.util, json, sys
from pathlib import Path
source = Path(sys.argv[1])
spec = importlib.util.spec_from_file_location("watcher_launcher_stdfix", source)
launcher = importlib.util.module_from_spec(spec)
spec.loader.exec_module(launcher)
for op in json.loads(Path(sys.argv[2]).read_text(encoding="utf-8")):
    try:
        if op["op"] == "note":
            launcher._note(Path(op["home"]), op["text"])
        else:
            launcher._complain(Path(op["home"]), op["text"])
    except UnicodeEncodeError:
        pass  # _complain lets it through (it catches OSError alone); the host has no caller to hand it to
"""

OLD = b"[2026-01-01 00:00:00] "
NOTE = "watcher host: car_start refused (bad_request); not starting"
COMPLAIN = "car_core.dll could not be loaded from X (no such file); not starting"
# (name, launcher.log's bytes or None, errors.log's bytes or None, [(op, text), ...]); None: the file is not there, "dir":
# a folder in its place.
NOTE_CASES = [
    ("no logs folder", None, None, [("note", "launcher started (pid 1)"), ("complain", COMPLAIN)]),
    ("the review's steps: one CRLF line", OLD + b"watcher launcher started (pid 1)\r\n", None,
     [("note", NOTE), ("complain", COMPLAIN)]),
    ("LF lines", OLD + b"one\n" + OLD + b"two\n", b"[x] old error\n", [("note", NOTE), ("complain", COMPLAIN)]),
    ("mixed ends and a lone CR", b"a\r\nb\nc\rd\r\n\r\ne", None, [("note", NOTE)]),
    ("every break splitlines knows", "p\u2028q\u0085r\u2029s\x0bt\x0cu\x1cv\x1dw\x1ex\n".encode("utf-8"), None,
     [("note", NOTE)]),
    ("a byte order mark", b"\xef\xbb\xbf" + OLD + b"first\r\n", b"\xef\xbb\xbf[x] e\r\n", [("note", NOTE), ("complain", "c")]),
    ("bytes that are not UTF-8", b"\xff\xfe bad \xe2\x82 cut \xed\xa0\x80 surrogate \xc0\xaf long \xf4\x90\x80\x80 big"
     b" \xf0\x9f\x98 four \x80 lone\r\n", None, [("note", NOTE)]),
    ("199 lines", b"".join(OLD + b"old %d\r\n" % n for n in range(199)), None, [("note", NOTE), ("note", "again")]),
    ("200 lines", b"".join(OLD + b"old %d\r\n" % n for n in range(200)), None, [("note", NOTE)]),
    ("201 lines", b"".join(OLD + b"old %d\r\n" % n for n in range(201)), None, [("note", NOTE)]),
    ("260 lines", b"".join(OLD + b"old %d\n" % n for n in range(260)), None, [("note", NOTE), ("note", NOTE)]),
    ("an empty file", b"", b"", [("note", NOTE), ("complain", COMPLAIN)]),
    ("only line breaks", b"\r\n\n\r\n", None, [("note", NOTE)]),
    ("no break at the end", OLD + b"last", b"[x] no break", [("note", NOTE), ("complain", COMPLAIN)]),
    ("texts with breaks of their own", None, None, [("note", "two\nlines"), ("note", "a\rreturn"), ("note", ""),
                                                    ("complain", "c\nd"), ("note", "after"), ("note", "x\u2028y")]),
    ("words in other scripts", None, None, [("note", "시작 é ✓ 𝒳 ا"), ("complain", "실패 𝒳")]),
    ("a lone surrogate", OLD + b"kept?\r\n", b"[x] kept\r\n", [("note", "bad \ud800 text"), ("complain", "bad \udfff")]),
    ("a lone surrogate, no files", None, None, [("complain", "bad \ud800"), ("note", "bad \udc00")]),
    ("launcher.log is a folder", "dir", "dir", [("note", NOTE), ("complain", COMPLAIN)]),
]


class HostNoteDiff(HostCase):
    def lay_out(self, home: Path, launcher, errors) -> None:
        for name, content in (("launcher.log", launcher), ("errors.log", errors)):
            if content is None:
                continue
            (home / "logs").mkdir(parents=True, exist_ok=True)
            if content == "dir":
                (home / "logs" / name).mkdir()
            else:
                (home / "logs" / name).write_bytes(content)

    def files(self, home: Path) -> dict:
        return {name: masked(read(home / "logs" / name)) if read(home / "logs" / name) is not None else None
                for name in ("launcher.log", "errors.log")}

    def test_note_and_complain_write_the_launchers_bytes(self):
        work = self.profile("note")
        exe = self.probe("probe")
        source = work / "watcher_launcher.py"
        shown = subprocess.run(["git", "show", "%s:scripts/watcher_launcher.py" % reference.TAG], capture_output=True,
                               cwd=str(ROOT), creationflags=NO_WINDOW)
        self.assertEqual(shown.returncode, 0, shown.stderr)
        source.write_bytes(shown.stdout)
        ops = {"py": [], "rs": []}
        for number, (name, launcher, errors, steps) in enumerate(NOTE_CASES):
            for side in ("py", "rs"):
                home = work / side / str(number)
                home.mkdir(parents=True)
                self.lay_out(home, launcher, errors)
                ops[side] += [{"op": op, "home": str(home), "text": text} for op, text in steps]
        for side in ("py", "rs"):
            (work / (side + ".json")).write_text(json.dumps(ops[side]), encoding="utf-8")
        made = reference.run(REFERENCE_NOTE, str(source), str(work / "py.json"), profile=self.profile("reference"))
        self.assertEqual(made.returncode, 0, made.stderr[-4000:].decode("utf-8", "replace"))
        self.run_probe(exe, "note", work / "rs.json", profile=self.profile("host"))
        for number, (name, _launcher, _errors, _steps) in enumerate(NOTE_CASES):
            with self.subTest(name):
                self.assertEqual(self.files(work / "py" / str(number)), self.files(work / "rs" / str(number)))
        RECORD.append("stdfix F2: %d launcher.log / errors.log cases equal to the tag's _note and _complain"
                      % len(NOTE_CASES))

if __name__ == "__main__":
    unittest.main()
