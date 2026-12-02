"""portfixb b3, AUDIT-v0628 :38: `Path(text).resolve()` where the bundled Python 3.14.10's `ntpath.realpath` raises.

The one realpath (car-machine `winpath::realpath_os`) answers Err with the Windows error number where the reference raises
an OSError its walk does not pass over; car-platform's `paths::realpath` answered the path made absolute there instead. A
device that is not a file system - `\\\\.\\GLOBALROOT\\Device\\Null`, any name under `\\Device\\` that names no volume - is
one: CreateFileW opens it, GetFinalPathNameByHandleW answers ERROR_INVALID_HANDLE (6), and `realpath` raises OSError
[WinError 6]. A person's Codex home is the reachable door (the Settings' `codex_homes`, the Dashboard's Add): `homes.key`
of such a path raises OSError in the tag, where the port gave a key. car-platform's `paths::resolve_text` is now what every
product `Os::resolve` answers with (car-control's host, car-codex's system, car-harness's stand-in), the class mapped as
CPython maps a winerror (`pyfile::os_error_class`). The paths are this PC's devices only by name: every Windows has
`\\Device\\Null`, and a device that is not there answers the same 6.
"""
from __future__ import annotations

from rustdiff.settingsdiff import Family

RECORD: list[str] = []

SCRIPT = r'''
from codex_auto_resume import homes
B = chr(92)
DEVICE = B + B + "." + B + "GLOBALROOT" + B + "Device" + B
cases = []
for path in [DEVICE + "Null", B + B + "?" + B + "GLOBALROOT" + B + "Device" + B + "Null", DEVICE + "Null" + B + "x",
             DEVICE + "Null" + B + "x" + B + "y", DEVICE + "NoSuchDeviceOfPortfixb", DEVICE + "null",
             DEVICE + "Null/x", "//./GLOBALROOT/Device/Null",
             # beside them, paths whose walk the reference passes over: equal before and after
             B + B + "." + B + "GLOBALROOT", B + B + "." + B + "NUL", "C:" + B + "Codex" + B + "work",
             B + B + "?" + B + "C:" + B + "Codex" + B + "work"]:
    cases += [["homes.key", path], ["homes.as_written", path]]
ops = {"homes.key": homes.key, "homes.as_written": homes.as_written}
finish(cases, ops)
'''


class ResolveRaisesDiff(Family):
    def test_a_device_path_raises_as_the_tag_raises(self):
        done = self.family(SCRIPT, label="realpath-errors", expect=24)
        raised = [result for case, result in zip(done["cases"], done["results"])
                  if case[0] == "homes.key" and "error" in result]
        # The tag itself: the five device paths under \Device\ raise; the rest give a key.
        self.assertGreaterEqual(len(raised), 5, done["results"])
        RECORD.append("realpath errors: %d homes.key/as_written cases over device paths equal the tag's (%d raise OSError)"
                      % (len(done["cases"]), len(raised)))
