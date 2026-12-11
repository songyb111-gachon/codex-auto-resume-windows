"""The watcher host's steady work leaves no garbage behind (seat memfix, gate check 6 of the v0.6.27 final).

The host's pump pulls the core's next event four times a second, and before each pull it looks at the file the host was
started from (HostImage, gui/HostPump.cs). A look that made strings - "<volume>:<index>", 2-3 KB a second - filled the
.NET runtime's youngest generation for hours between its collections, and the host's private memory climbed with it
through the soak's hour (tests/rustdiff/soak.py: +1.84 and +2.69 MiB against v0.6.26's +0.08 and +0.85). The look now
compares two numbers.

The test compiles the host's sources (gui/host.sources, as make_gui.ps1 does) with a console entry of its own, makes a
pump over a scratch file, and runs the pump's own look 20,000 times - about 80 minutes of a running host - counting the
bytes the runtime handed out meanwhile (AppDomain.MonitoringTotalAllocatedMemorySize, read after a collection). No
window, no core: the pump is never started, so car_core.dll is never loaded.
"""

from __future__ import annotations

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_host_shell  # noqa: E402

LOOKS = 20000
# The runtime counts allocations by its allocation quantum (8 KiB): a few quanta are noise, 20,000 strings are not.
MOST_BYTES = 64 * 1024

HARNESS = r"""
using System;
using System.Reflection;

namespace CodexAutoResume
{
    internal static class HostLookHarness
    {
        private static int Main(string[] args)
        {
            AppDomain.MonitoringIsEnabled = true;
            var pump = new HostPump(IntPtr.Zero, args[0]);
            MethodInfo method = typeof(HostPump).GetMethod("LookAtImage", BindingFlags.Instance | BindingFlags.NonPublic);
            var look = (Action)Delegate.CreateDelegate(typeof(Action), pump, method);
            int looks = int.Parse(args[1], System.Globalization.CultureInfo.InvariantCulture);
            for (int i = 0; i < 100; i++) look();
            GC.Collect();
            GC.WaitForPendingFinalizers();
            GC.Collect();
            long before = AppDomain.CurrentDomain.MonitoringTotalAllocatedMemorySize;
            for (int i = 0; i < looks; i++) look();
            GC.Collect();
            GC.WaitForPendingFinalizers();
            GC.Collect();
            long after = AppDomain.CurrentDomain.MonitoringTotalAllocatedMemorySize;
            Console.WriteLine(after - before);
            return 0;
        }
    }
}
"""


def build_harness(folder: Path) -> Path:
    harness = folder / "HostLookHarness.cs"
    harness.write_text(HARNESS, encoding="utf-8")
    exe = folder / "HostLookHarness.exe"
    done = subprocess.run([str(test_host_shell.CSC), "-nologo", "-target:exe", "-platform:x64", "-optimize+",
                           "-warnaserror", "-reference:System.dll", "-reference:System.Drawing.dll",
                           "-main:CodexAutoResume.HostLookHarness", "-out:" + str(exe)]
                          + [str(ROOT / name) for name in test_host_shell.sources()] + [str(harness)],
                          capture_output=True, encoding="locale", errors="replace",
                          creationflags=test_host_shell.NO_WINDOW)
    if done.returncode != 0:
        raise AssertionError(done.stdout + done.stderr)
    return exe


@unittest.skipUnless(test_host_shell.CSC.is_file(), "the in-box C# compiler is not on this PC")
class LookTests(unittest.TestCase):
    def test_the_pumps_look_at_its_program_allocates_nothing(self):
        with tempfile.TemporaryDirectory(prefix="car-host-memory-") as scratch:
            folder = Path(scratch)
            exe = build_harness(folder)
            program = folder / "CodexAutoResume.exe"
            program.write_bytes(b"MZ")
            done = subprocess.run([str(exe), str(program), str(LOOKS)], capture_output=True, encoding="utf-8",
                                  errors="replace", timeout=300, cwd=scratch, creationflags=test_host_shell.NO_WINDOW)
            self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
            allocated = int(done.stdout.strip().splitlines()[-1])
            self.assertLessEqual(allocated, MOST_BYTES,
                                 "%d looks allocated %d bytes: the host's pump leaves garbage four times a second"
                                 % (LOOKS, allocated))


if __name__ == "__main__":
    unittest.main()
