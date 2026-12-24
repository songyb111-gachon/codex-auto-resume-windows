"""The watcher host's steady work leaves no garbage behind (seat memfix, gate check 6 of the v0.6.27 final).

The host's pump pulls the core's next event four times a second, and before each pull it looks at the file the host was
started from (HostImage, src/gui/HostPump.cs). A look that made strings - "<volume>:<index>", 2-3 KB a second - filled the
.NET runtime's youngest generation for hours between its collections, and the host's private memory climbed with it
through the soak's hour (tests/rustdiff/soak.py: +1.84 and +2.69 MiB against v0.6.26's +0.08 and +0.85). The look now
compares two numbers.

The test compiles the host's sources (src/gui/host.sources, as make_gui.ps1 does) with a console entry of its own, makes a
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


# Seat memfix2: the soak's 24 hours still rose +6.51 MiB against v0.6.26's +3.12, linearly (about +0.27 MiB an hour).
# The core's probe (soak.py --probe) put it in the process heap that car_core.dll allocates from (Rust's System allocator
# and SQLite's malloc both take it): over 345 accelerated events its committed pages went 5.9 -> 10.0 MiB while what its
# blocks held went 2.4 -> 3.6 MiB. Each tick reads more as the world grows (the newest records, the failed turns, the
# state database's pages) and frees it again; Windows' default heap kept every page it had once committed for that, the
# longer-lived blocks made between reads scattered over them. HeapSetInformation(HeapOptimizeResources) after each tick
# gave nothing back (the pages are not wholly free). The host now asks Windows for the segment heap in its manifest
# (src/gui/host.manifest, heapType SegmentHeap): the same blocks, and the pages a read freed are handed back between ticks.
# On the soak's script the accelerated run's private commit rose +0.4 MiB in 45 minutes against +1.1 to +2.4 without it.

HEAP_HARNESS = r"""
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

internal static class HeapHarness
{
    // N events of a growing world on the process heap (LocalAlloc's, the heap Rust's and SQLite's blocks come from):
    // each event's tick reads more than the last and frees it, and keeps a page and a few entries for good.
    private static int Main(string[] args)
    {
        int events = int.Parse(args[0], System.Globalization.CultureInfo.InvariantCulture);
        var kept = new List<IntPtr>();
        var random = new Random(7);
        long first = 0;
        for (int e = 0; e < events; e++)
        {
            var read = new List<IntPtr>();
            int blocks = 200 + e * 12;
            for (int i = 0; i < blocks; i++) read.Add(Marshal.AllocHGlobal(32 + random.Next(2000)));
            kept.Add(Marshal.AllocHGlobal(4400));
            for (int k = 0; k < 4; k++) kept.Add(Marshal.AllocHGlobal(64 + random.Next(200)));
            foreach (IntPtr block in read) Marshal.FreeHGlobal(block);
            if (e == events / 10) first = Private();
        }
        // The pause between two ticks.
        System.Threading.Thread.Sleep(int.Parse(args[1], System.Globalization.CultureInfo.InvariantCulture));
        Console.WriteLine(Private() - first);
        GC.KeepAlive(kept);
        return 0;
    }

    private static long Private()
    {
        using (var self = System.Diagnostics.Process.GetCurrentProcess())
        {
            return self.PrivateMemorySize64;
        }
    }
}
"""
HEAP_EVENTS = 600
PAUSE_MS = 4000
# Measured here: 8.5 MB with the host's manifest, 17.5 MB with Windows' default heap (the same program, the manifest
# without heapType). The kept blocks alone are about 3 MB.
MOST_GROWTH = 12 * 1024 * 1024


def build_heap_harness(folder: Path, manifest: Path, name: str) -> Path:
    source = folder / "HeapHarness.cs"
    source.write_text(HEAP_HARNESS, encoding="utf-8")
    exe = folder / (name + ".exe")
    done = subprocess.run([str(test_host_shell.CSC), "-nologo", "-target:exe", "-platform:x64", "-optimize+",
                           "-warnaserror", "-out:" + str(exe), "-win32manifest:" + str(manifest), str(source)],
                          capture_output=True, encoding="locale", errors="replace",
                          creationflags=test_host_shell.NO_WINDOW)
    if done.returncode != 0:
        raise AssertionError(done.stdout + done.stderr)
    return exe


def growth(exe: Path, cwd: str) -> int:
    done = subprocess.run([str(exe), str(HEAP_EVENTS), str(PAUSE_MS)], capture_output=True, encoding="utf-8",
                          errors="replace", timeout=300, cwd=cwd, creationflags=test_host_shell.NO_WINDOW)
    if done.returncode != 0:
        raise AssertionError(done.stdout + done.stderr)
    return int(done.stdout.strip().splitlines()[-1])


def compared(host, default, runs: int = 3) -> tuple:
    """(the most the host's heap kept, the most Windows' default heap kept, whether the host's is better), over `runs`
    runs of each. The segment heap keeps the same each run (8.85 to 9.82 MB in 12 runs here, 2026-12-21); the default
    heap mostly 17.5 to 17.9 MB, but now and then it gives more back (11.0, 10.86, 10.1 MB: one run in ten), which is how
    CI run 50673997789 failed once. Its most over three runs is low only where all three were (one in a thousand), and
    the heap the manifest asks for, lost, keeps as much as that most."""
    hosts, defaults = [], []
    for _ in range(runs):
        hosts.append(host())
        defaults.append(default())
    return max(hosts), max(defaults), max(hosts) < max(defaults) * 0.7


def without_heap_type(text: str) -> str:
    start = text.index("<heapType")
    return text[:start] + text[text.index("</heapType>", start) + len("</heapType>"):]


class ManifestTests(unittest.TestCase):
    def test_the_host_asks_for_the_segment_heap(self):
        manifest = (test_host_shell.GUI / "host.manifest").read_text(encoding="utf-8")
        self.assertRegex(manifest, r'<windowsSettings>\s*(<!--[^>]*-->\s*<longPathAware xmlns="http://'
                                   r'schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>\s*)'
                                   r'<heapType xmlns="http://schemas.microsoft.com/SMI/2020/'
                                   r'WindowsSettings">SegmentHeap</heapType>\s*</windowsSettings>')


@unittest.skipUnless(test_host_shell.CSC.is_file(), "the in-box C# compiler is not on this PC")
class HeapTests(unittest.TestCase):
    def test_a_growing_worlds_reads_are_handed_back_between_ticks(self):
        with tempfile.TemporaryDirectory(prefix="car-host-heap-") as scratch:
            folder = Path(scratch)
            host_manifest = test_host_shell.GUI / "host.manifest"
            plain = folder / "plain.manifest"
            text = host_manifest.read_text(encoding="utf-8")
            plain.write_text(without_heap_type(text) if "<heapType" in text else text, encoding="utf-8")
            built, plainly = build_heap_harness(folder, host_manifest, "host"), build_heap_harness(folder, plain, "default")
            host, default, better = compared(lambda: growth(built, scratch), lambda: growth(plainly, scratch))
            self.assertLessEqual(host, MOST_GROWTH,
                                 "%d events grew the host's private memory %d bytes (Windows' default heap: %d)"
                                 % (HEAP_EVENTS, host, default))
            print("\nthe segment heap: %d against %d" % (host, default), file=sys.stderr)
            self.assertTrue(better, "the host's heap kept %d bytes, Windows' default heap %d: no better" % (host, default))

    def test_the_default_heap_put_back_is_found_however_often_it_is_measured(self):
        """The fault the comparison is for, planted: the host's program built without the segment heap is no better."""
        with tempfile.TemporaryDirectory(prefix="car-host-heap-") as scratch:
            folder = Path(scratch)
            plain = folder / "plain.manifest"
            plain.write_text(without_heap_type((test_host_shell.GUI / "host.manifest").read_text(encoding="utf-8")), encoding="utf-8")
            built, plainly = build_heap_harness(folder, plain, "host"), build_heap_harness(folder, plain, "default")
            host, default, better = compared(lambda: growth(built, scratch), lambda: growth(plainly, scratch))
            print("\nthe default heap put back: %d against %d" % (host, default), file=sys.stderr)
            self.assertFalse(better)

    def test_a_run_that_gave_more_back_is_not_what_decides(self):
        def runs(*numbers):
            left = list(numbers)
            return lambda: left.pop(0)
        # CI run 50673997789 attempt 1's pair, then two as the runs here measured.
        self.assertEqual(compared(runs(8937472, 8945664, 9818112), runs(10858496, 17543168, 17620992)), (9818112, 17620992, True))
        self.assertFalse(compared(runs(17543168, 11001856, 17616896), runs(17571840, 17473536, 11001856))[2],
                         "the default heap as the host's, with one run that gave more back on each side")
        self.assertFalse(compared(runs(11001856, 10117120, 17653760), runs(17555456, 17571840, 17891328))[2],
                         "the default heap as the host's, low twice in three")

    def test_the_host_is_built_with_the_segment_heap(self):
        with tempfile.TemporaryDirectory(prefix="car-host-heap-") as scratch:
            data = test_host_shell.build_host(Path(scratch)).read_bytes()
            self.assertIn(b">SegmentHeap</heapType>", data)


if __name__ == "__main__":
    unittest.main()
