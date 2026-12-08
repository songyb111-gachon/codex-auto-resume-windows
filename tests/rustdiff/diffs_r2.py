"""Seat R2's diffs (stage 3 and its one audit FIX), against the reference tag.

* KeptMutexDiff - a named mutex a lower-integrity process made first (here: made first by the side's own process
  with a Low mandatory label, `S:(ML;;NW;;;LW)`, which is what a Low process's object looks like), then taken through
  the kept report mutex: the reference's `report/flow.ReportMutex.take()` and car-platform's `sync::KeptMutex::take`
  (through the platform probe, `op: kept_mutex_squatted`). Both refuse it as busy - EQUAL. The reference then closes
  the value `_refuse_if_squatted` already closed a second time and car-platform does not (AUDIT-v0628 "KeptMutex closes
  a squatted mutex once"); that second close answers nothing either side reports (outside a debugger CloseHandle of a
  closed value fails silently, and strict handle checks do not cover it), so it has no case here and no intended entry:
  the rails' entries need a case whose two answers differ.

Each side runs in a process of its own, with the scratch environment both sides share (reference.scratch_environment). Run by run.py, or alone: `python -X utf8 tests/rustdiff/diffs_r2.py`.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
for entry in (ROOT / "src", ROOT / "tests"):
    if str(entry) not in sys.path:
        sys.path.insert(0, str(entry))

from rustdiff import advref, intended, reference  # noqa: E402
from rustdiff.platform_diffs import build_probe, probe_path  # noqa: E402

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
RECORD: list[str] = []

SQUAT_SCRIPT = r'''
import ctypes, json, sys, types
from ctypes import wintypes
from pathlib import Path
request = json.load(sys.stdin)
kernel = ctypes.WinDLL("kernel32", use_last_error=True)
advapi = ctypes.WinDLL("advapi32", use_last_error=True)
descriptor = ctypes.c_void_p()
advapi.ConvertStringSecurityDescriptorToSecurityDescriptorW.argtypes = [
    wintypes.LPCWSTR, wintypes.DWORD, ctypes.POINTER(ctypes.c_void_p), ctypes.c_void_p]
assert advapi.ConvertStringSecurityDescriptorToSecurityDescriptorW("S:(ML;;NW;;;LW)", 1, ctypes.byref(descriptor), None)
class Attributes(ctypes.Structure):
    _fields_ = [("nLength", wintypes.DWORD), ("lpSecurityDescriptor", ctypes.c_void_p), ("bInheritHandle", wintypes.BOOL)]
attributes = Attributes(ctypes.sizeof(Attributes), descriptor, False)
kernel.CreateMutexW.argtypes = [ctypes.c_void_p, wintypes.BOOL, wintypes.LPCWSTR]
kernel.CreateMutexW.restype = wintypes.HANDLE
squatter = kernel.CreateMutexW(ctypes.byref(attributes), False, request["name"])
assert squatter
from codex_auto_resume_advanced.report import flow
mutex = flow.ReportMutex(types.SimpleNamespace(advanced_dir=Path(".")))
mutex.name = request["name"]
try:
    answer = "abandoned" if mutex.take() else "taken"
except flow.Busy:
    answer = "busy"
except BaseException as error:
    answer = "raised " + type(error).__name__
print(json.dumps(answer))
'''


def ended(code: int) -> str:
    return "ended with %#010x" % (code & 0xFFFFFFFF)


def reference_take(name: str, profile: Path) -> str:
    done = advref.run(SQUAT_SCRIPT, profile=profile, stdin=json.dumps({"name": name}).encode())
    if done.returncode != 0:
        return ended(done.returncode)
    return json.loads(done.stdout.decode("utf-8").strip().splitlines()[-1])


def rust_take(name: str, profile: Path) -> str:
    if not probe_path().is_file():
        build_probe()
    environment = reference.scratch_environment(profile)
    line = json.dumps({"op": "kept_mutex_squatted", "name": name}) + "\n"
    done = subprocess.run([str(probe_path())], input=line.encode(), capture_output=True, env=environment,
                          cwd=str(profile), creationflags=NO_WINDOW, timeout=120)
    if done.returncode != 0:
        return ended(done.returncode)
    reply = json.loads(done.stdout.decode("utf-8").strip().splitlines()[-1])
    if "error" in reply:
        raise AssertionError("probe: %s" % reply["error"])
    return reply["ok"]


class KeptMutexDiff(unittest.TestCase):
    def test_a_squatted_kept_mutex(self):
        with tempfile.TemporaryDirectory(prefix="diffs-r2-") as scratch:
            profile = Path(scratch)
            case = "a squatted kept mutex"
            name = "car-diffs-r2-%d" % os.getpid()
            ours = reference_take(name + "-ref", profile)
            theirs = rust_take(name + "-rust", profile)
            RECORD.append("R2 %s: reference %s, rust %s" % (case, ours, theirs))
            intended.held(self, case, ours, theirs)


if __name__ == "__main__":
    unittest.main()
