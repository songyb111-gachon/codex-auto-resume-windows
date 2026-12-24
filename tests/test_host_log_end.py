"""The watcher host's last log lines (v0.6.27, seat auditbugs; DEFERRED 0-00 "HostLog's queue not drained at the end").

The surfaces' log line goes to the core's `log` action through HostLog (src/gui/HostMain.cs), one worker at a time on the
thread pool - a background thread. Main returned its exit code as soon as the message loop ended, so the lines the
surfaces said last, as the watcher ended, could still be queued or on their way, and the process's end cut them off:
neither the watcher's log nor launcher.log had them. Main now waits for them (HostLog.Flush, bounded by
HostMain.LogDrainMilliseconds) before it returns.

* the order in Main: the message loop, then the flush, then the exit code;
* the flush, on the host's own sources compiled with a probe: lines written to a HostLog whose core takes them only
  once Main's thread is waiting in the flush - every line is taken before the flush returns. The probe opens the gate
  when it sees the waiting thread blocked (its ThreadState), so nothing is timed: a flush that does not wait returns
  with the gate still shut and no line taken.

No window is made and no core is loaded: the probe hands the HostLog its own IHostActions.
"""

from __future__ import annotations

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GUI = ROOT / "src" / "gui"
CSC = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET" / "Framework64" / "v4.0.30319" / "csc.exe"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)

LINES = 200

PROBE = r"""
using System;
using System.Collections.Generic;
using System.Threading;

namespace CodexAutoResume
{
    internal sealed class GatedActions : IHostActions
    {
        internal readonly ManualResetEvent Gate = new ManualResetEvent(false);
        internal readonly ManualResetEvent Entered = new ManualResetEvent(false);
        internal int Taken;

        public string Post(string action, IDictionary<string, object> fields)
        {
            Entered.Set();
            Gate.WaitOne();
            Interlocked.Increment(ref Taken);
            return "{\"ok\": true}";
        }
    }

    internal static class HostLogEndProbe
    {
        private static int Main(string[] args)
        {
            var actions = new GatedActions();
            var log = new HostLog(args[0], actions);
            int count = int.Parse(args[1]);
            for (int i = 0; i < count; i++) log.Write("line " + i);
            actions.Entered.WaitOne();
            Thread main = Thread.CurrentThread;
            var opener = new Thread(() =>
            {
                // The core takes the lines only once the host's end is waiting for them.
                while ((main.ThreadState & ThreadState.WaitSleepJoin) == 0) Thread.Yield();
                actions.Gate.Set();
            });
            opener.IsBackground = true;
            opener.Start();
            bool drained = log.Flush(HostMain.LogDrainMilliseconds);
            Console.Out.Write(Volatile.Read(ref actions.Taken) + " " + (drained ? "drained" : "left"));
            return 0;
        }
    }
}
"""


def listed_sources() -> list:
    names = []
    for line in (GUI / "host.sources").read_text(encoding="utf-8").splitlines():
        line = line.split("#", 1)[0].strip()
        if line and not line.startswith("["):
            names.append(str(ROOT / line))
    return names


class SourceTests(unittest.TestCase):
    def test_main_flushes_the_log_after_the_loop_and_before_it_returns(self):
        text = (GUI / "HostMain.cs").read_text(encoding="utf-8")
        start = text.index("private static int Main(string[] args)")
        body = text[start:text.index("\n        }\n", start)]
        loop = body.index("HostWindow.Loop();")
        flush = body.index("log.Flush(LogDrainMilliseconds);")
        returned = body.rindex("return exitCode;")
        self.assertLess(loop, flush)
        self.assertLess(flush, returned)
        # The surfaces Main makes log through that same HostLog.
        self.assertRegex(body, r"var log = new HostLog\(home, new HostActionsPost\(\)\);")
        self.assertIn("window.Surfaces = MakeSurfaces(log);", body)
        self.assertRegex(text, r"internal const int LogDrainMilliseconds = \d+;")


@unittest.skipUnless(CSC.is_file(), "the in-box C# compiler is not here")
class FlushTests(unittest.TestCase):
    def test_every_line_written_before_the_end_is_handed_on_before_it(self):
        with tempfile.TemporaryDirectory(prefix="car-v0627-auditbugs-hostlog-") as folder:
            folder = Path(folder)
            probe = folder / "HostLogEndProbe.cs"
            probe.write_text(PROBE, encoding="utf-8")
            exe = folder / "HostLogEndProbe.exe"
            built = subprocess.run([str(CSC), "-nologo", "-target:exe", "-platform:x64", "-optimize+",
                                    "-reference:System.dll", "-reference:System.Drawing.dll",
                                    "-main:CodexAutoResume.HostLogEndProbe", "-out:" + str(exe),
                                    *listed_sources(), str(probe)],
                                   capture_output=True, encoding="locale", errors="replace", creationflags=NO_WINDOW)
            self.assertEqual(built.returncode, 0, built.stdout + built.stderr)
            home = folder / "home"
            home.mkdir()
            ran = subprocess.run([str(exe), str(home), str(LINES)], capture_output=True, encoding="utf-8",
                                 timeout=120, creationflags=NO_WINDOW)
            self.assertEqual(ran.returncode, 0, ran.stderr)
            self.assertEqual(ran.stdout, "%d drained" % LINES,
                             "the host's end did not wait for the lines still queued: they die with the process")
            # Every line was the core's to take: none was noted in launcher.log instead.
            self.assertFalse((home / "logs" / "launcher.log").exists())


if __name__ == "__main__":
    unittest.main()
