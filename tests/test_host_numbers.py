"""What the watcher host hands over for the watcher's number line (v0.6.28, seat line; src/gui/HostMain.cs HostNumbers).

Once a minute the host posts the `numbers` action: its managed heap, its full collections and the popup's openings, three
whole numbers and nothing else. The core writes them into logs\\numbers.log (car-watcher numbers.rs, whose tests hold the
line itself).

* the source: Main starts it, the popup counts an opening where it is shown, no text is among its fields;
* the post, on the host's own sources compiled with a probe: the three numbers as the core reads them (a whole number,
  never 1.5E7), and a post that throws is swallowed.

No window is made and no core is loaded: the probe hands HostNumbers its own IHostActions.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_host_log_end import CSC, GUI, NO_WINDOW, listed_sources  # noqa: E402

PROBE = r"""
using System;
using System.Collections.Generic;

namespace CodexAutoResume
{
    internal sealed class ToldActions : IHostActions
    {
        public string Post(string action, IDictionary<string, object> fields)
        {
            var copy = new Dictionary<string, object>(fields);
            copy["action"] = action;
            Console.Out.WriteLine(Json.Write(copy));
            return "{\"ok\": true}";
        }
    }

    internal sealed class RefusingActions : IHostActions
    {
        public string Post(string action, IDictionary<string, object> fields)
        {
            throw new InvalidOperationException("the core is gone");
        }
    }

    internal static class HostNumbersProbe
    {
        private static int Main()
        {
            var held = new byte[40000000];
            PopupWindow.Openings = 7;
            HostNumbers.Post(new ToldActions());
            HostNumbers.Post(new RefusingActions());
            Console.Out.WriteLine("returned");
            GC.KeepAlive(held);
            return 0;
        }
    }
}
"""


class SourceTests(unittest.TestCase):
    def test_main_starts_it_and_the_popup_counts_where_it_is_shown(self):
        main = (GUI / "HostMain.cs").read_text(encoding="utf-8")
        body = main[main.index("private static int Main(string[] args)"):]
        self.assertIn("HostNumbers.Start(new HostActionsPost());", body[:body.index("HostWindow.Loop();")])
        popup = (GUI / "PopupWindow.cs").read_text(encoding="utf-8")
        self.assertEqual(popup.count("Openings++;"), 1)
        present = popup.index("Openings++;")
        self.assertRegex(popup[present - 900:present], r"\bvoid Present\(")

    def test_its_fields_are_three_numbers(self):
        main = (GUI / "HostMain.cs").read_text(encoding="utf-8")
        body = main[main.index("internal static class HostNumbers"):]
        fields = re.findall(r'fields\["(\w+)"\] = \((\w+)\)', body[:body.index("actions.Post(")])
        self.assertEqual(fields, [("managed", "double"), ("collections", "double"), ("popups", "double")])


@unittest.skipUnless(CSC.is_file(), "the in-box C# compiler is not here")
class PostTests(unittest.TestCase):
    def test_the_core_gets_three_whole_numbers_and_a_failing_post_is_swallowed(self):
        with tempfile.TemporaryDirectory(prefix="car-v0628-line-numbers-") as folder:
            folder = Path(folder)
            probe = folder / "HostNumbersProbe.cs"
            probe.write_text(PROBE, encoding="utf-8")
            exe = folder / "HostNumbersProbe.exe"
            built = subprocess.run([str(CSC), "-nologo", "-target:exe", "-platform:x64", "-optimize+",
                                    "-reference:System.dll", "-reference:System.Drawing.dll",
                                    "-main:CodexAutoResume.HostNumbersProbe", "-out:" + str(exe),
                                    *listed_sources(), str(probe)],
                                   capture_output=True, encoding="locale", errors="replace", creationflags=NO_WINDOW)
            self.assertEqual(built.returncode, 0, built.stdout + built.stderr)
            ran = subprocess.run([str(exe)], capture_output=True, encoding="utf-8", timeout=120,
                                 creationflags=NO_WINDOW)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        line, returned = ran.stdout.splitlines()
        self.assertEqual(returned, "returned")
        found = json.loads(line)
        self.assertEqual(sorted(found), ["action", "collections", "managed", "popups"])
        self.assertEqual((found["action"], found["popups"]), ("numbers", 7))
        # As the core's JSON reads them: an exponent or a point would make a number no whole one, and it would be left out.
        for name in ("collections", "managed", "popups"):
            self.assertIs(type(found[name]), int, line)
        self.assertGreater(found["managed"], 40000000)


if __name__ == "__main__":
    unittest.main()
