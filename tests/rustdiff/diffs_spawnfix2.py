"""Seat spawnfix2: car-platform's listed start starts a child as v0.6.26's `subprocess.Popen` does on the bundled 3.14.10
(and, for the two launchers, as .NET Framework's `Process.Start` does).

The child is a small C# program built here with the in-box compiler (`SpawnReport`): it says which file it is
(GetModuleFileNameW), the command line Windows handed it, and what its three standard handles are. The reference side
is the bundled Python itself - `subprocess.Popen` / `subprocess.run` with the arguments the tag's callers pass - and the
Rust side is car-platform's probe (`listed`, `listed_parentless`). Every case runs both on the same scratch layout:

* Lookup   - a bare name, a relative path with a folder, a full path with no extension, a dotted bare name, a name only
             the child's PATH holds, a missing program and a missing working folder: the same copy runs, or the same
             Windows error; with and without NoDefaultCurrentDirectoryInExePath (the current folder searched, an odd
             reference behaviour kept).
* Line     - the command line the child sees, byte for byte, for arguments with spaces, quotes, backslashes, tabs,
             empty ones, Hangul; a program in a folder with a space; .NET's form against a C# `Process.Start`.
* Script   - a .cmd and a .bat with arguments (one carrying `&`, which cmd.exe runs as the reference's does): the
             same output and exit code.
* Nul      - the NUL streams are one NUL opened for reading and writing.
* Parentless - a parent with no standard handle (detached): a stream it does not give is a pipe at its end (stdin) or
             one nobody reads (stderr).
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import subprocess
import time
import unittest

from rustdiff.platform_diffs import NO_WINDOW, RECORD, Base, Probe, ref

CSC = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET" / "Framework64" / "v4.0.30319" / "csc.exe"

REPORT_CS = r'''
using System;
using System.Runtime.InteropServices;
using System.Text;
static class SpawnReport {
    [DllImport("kernel32.dll")] static extern IntPtr GetStdHandle(int n);
    [DllImport("kernel32.dll")] static extern int GetFileType(IntPtr h);
    [DllImport("kernel32.dll")] static extern bool GetConsoleMode(IntPtr h, out int mode);
    [DllImport("kernelbase.dll")] static extern bool CompareObjectHandles(IntPtr a, IntPtr b);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool WriteFile(IntPtr h, byte[] b, int n, out int w, IntPtr o);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool ReadFile(IntPtr h, byte[] b, int n, out int r, IntPtr o);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern int GetModuleFileNameW(IntPtr m, StringBuilder b, int n);
    static bool Console(IntPtr h) { int mode; return GetConsoleMode(h, out mode); }
    static string Kind(IntPtr h) {
        if (h == IntPtr.Zero || h.ToInt64() == -1) return "none";
        int type = GetFileType(h);
        if (type == 3) return "pipe";
        if (type == 2) return Console(h) ? "console" : "char";
        if (type == 1) return "disk";
        return "other";
    }
    static string Write(IntPtr h) {
        if (h == IntPtr.Zero) return "none";
        int written;
        return WriteFile(h, new byte[] { 120 }, 1, out written, IntPtr.Zero) ? "ok" : "fail " + Marshal.GetLastWin32Error();
    }
    static int Main() {
        var where = new StringBuilder(32768);
        GetModuleFileNameW(IntPtr.Zero, where, where.Capacity);
        IntPtr i = GetStdHandle(-10), o = GetStdHandle(-11), e = GetStdHandle(-12);
        string read;
        if (i == IntPtr.Zero) read = "none";
        else if (Console(i)) read = "console";
        else {
            var buffer = new byte[16]; int n;
            if (ReadFile(i, buffer, 16, out n, IntPtr.Zero)) read = n == 0 ? "eof" : "data " + n;
            else { int code = Marshal.GetLastWin32Error(); read = code == 109 ? "eof" : "fail " + code; }
        }
        string text = "where=" + where + "\nline=" + Environment.CommandLine + "\nin=" + Kind(i) + "\nout=" + Kind(o) +
                      "\nerr=" + Kind(e) + "\nsame_in_out=" + (i != IntPtr.Zero && o != IntPtr.Zero && CompareObjectHandles(i, o)) +
                      "\nsame_out_err=" + (o != IntPtr.Zero && e != IntPtr.Zero && CompareObjectHandles(o, e)) +
                      "\nwrite_in=" + Write(i) + "\nwrite_err=" + Write(e) + "\nread_in=" + read + "\n";
        string to = Environment.GetEnvironmentVariable("CAR_REPORT_TO");
        if (!string.IsNullOrEmpty(to)) { System.IO.File.WriteAllText(to + ".part", text); System.IO.File.Move(to + ".part", to); }
        try { var bytes = Encoding.UTF8.GetBytes(text); int w; WriteFile(o, bytes, bytes.Length, out w, IntPtr.Zero); } catch (Exception) { }
        return 7;
    }
}
'''

# .NET's `Process.Start` of argv[1] with argv[2] as its Arguments, standard output piped back (gui/McpLauncher.cs's
# ProcessStartInfo: UseShellExecute false, CreateNoWindow).
START_CS = r'''
using System;
using System.Diagnostics;
static class SpawnStart {
    static int Main(string[] args) {
        var info = new ProcessStartInfo(args[0], args[1]);
        info.UseShellExecute = false; info.CreateNoWindow = true;
        info.RedirectStandardInput = true; info.RedirectStandardOutput = true; info.RedirectStandardError = true;
        using (var process = Process.Start(info)) {
            process.StandardInput.Close();
            var said = new System.IO.MemoryStream();
            process.StandardOutput.BaseStream.CopyTo(said);
            process.WaitForExit();
            var bytes = said.ToArray();
            Console.OpenStandardOutput().Write(bytes, 0, bytes.Length);
            return process.ExitCode;
        }
    }
}
'''

# The child's environment block as Windows holds it, one `NAME=value` per line (GetEnvironmentStringsW).
ENVDUMP_CS = r'''
using System; using System.Runtime.InteropServices; using System.Text;
static class SpawnEnv {
    [DllImport("kernel32.dll")] static extern IntPtr GetEnvironmentStringsW();
    static void Main() {
        IntPtr at = GetEnvironmentStringsW(); var text = new StringBuilder();
        while (true) {
            string each = Marshal.PtrToStringUni(at);
            if (each.Length == 0) break;
            text.Append(each).Append('\n');
            at = IntPtr.Add(at, (each.Length + 1) * 2);
        }
        var bytes = Encoding.UTF8.GetBytes(text.ToString());
        Console.OpenStandardOutput().Write(bytes, 0, bytes.Length);
    }
}
'''

# The reference: what `subprocess.Popen` does with each case, run on the bundled 3.14.10.
POPEN = r'''
import json, os, subprocess, sys
request = json.load(sys.stdin)
answers = []
NAMES = {"null": subprocess.DEVNULL, "piped": subprocess.PIPE, "inherit": None}
for case in request["cases"]:
    saved_cwd, saved_env = os.getcwd(), dict(os.environ)
    if case.get("parent_cwd"):
        os.chdir(case["parent_cwd"])
    for name, value in (case.get("parent_env") or {}).items():
        if value is None:
            os.environ.pop(name, None)
        else:
            os.environ[name] = value
    streams = [NAMES[word] for word in case.get("streams", ["null", "piped", "null"])]
    env = dict(case["env"]) if case.get("env") is not None else None
    try:
        done = subprocess.run(case["argv"], stdin=streams[0], stdout=streams[1], stderr=streams[2], env=env,
                              cwd=case.get("cwd"), close_fds=True, shell=False,
                              creationflags=subprocess.CREATE_NO_WINDOW, timeout=120)
        answers.append({"stdout": (done.stdout or b"").decode("utf-8", "replace"), "code": done.returncode})
    except OSError as error:
        answers.append({"error": error.winerror})
    finally:
        os.chdir(saved_cwd)
        os.environ.clear()
        os.environ.update(saved_env)
print(json.dumps(answers))
'''

# The reference's parentless start: Python started detached (no standard handle, as pythonw's watcher has none) runs
# the case with `subprocess.run`.
PARENTLESS = r'''
import json, os, subprocess, sys
request = json.load(sys.stdin)
inner = os.path.join(request["folder"], "inner.py")
with open(inner, "w", encoding="utf-8") as handle:
    handle.write("""
import json, subprocess, sys
case = json.loads(sys.argv[1])
NAMES = {"null": subprocess.DEVNULL, "piped": subprocess.PIPE, "inherit": None}
streams = [NAMES[word] for word in case["streams"]]
subprocess.run(case["argv"], stdin=streams[0], stdout=streams[1], stderr=streams[2], env=dict(case["env"]),
               close_fds=True, creationflags=subprocess.CREATE_NO_WINDOW, timeout=60)
""")
subprocess.Popen([sys.executable, "-I", inner, json.dumps(request["case"])], creationflags=subprocess.DETACHED_PROCESS,
                 close_fds=True)
print(json.dumps("started"))
'''


def said(answer) -> dict:
    """The report's `name=value` lines, or the answer itself where the start failed."""
    if "stdout" not in answer:
        return answer
    lines = dict(line.split("=", 1) for line in answer["stdout"].splitlines() if "=" in line)
    lines["code"] = answer["code"]
    return lines


@unittest.skipUnless(CSC.is_file(), "the in-box C# compiler")
class SpawnDiff(Base):
    @classmethod
    def setUpClass(cls):
        super().setUpClass()
        cls.bin = cls.scratch / "bin"
        cls.bin.mkdir()
        for name, source in (("report", REPORT_CS), ("start", START_CS), ("envdump", ENVDUMP_CS)):
            (cls.bin / (name + ".cs")).write_text(source, encoding="utf-8")
            built = subprocess.run([str(CSC), "-nologo", "-optimize", "-out:" + str(cls.bin / (name + ".exe")),
                                    str(cls.bin / (name + ".cs"))], capture_output=True, creationflags=NO_WINDOW)
            if built.returncode != 0:
                raise AssertionError(built.stdout.decode("utf-8", "replace"))
        cls.report = cls.bin / "report.exe"

    def both(self, cases: list) -> list:
        """Each case started by the reference and by Rust: the pair of answers."""
        want = ref(POPEN, {"cases": cases}, self.profile)
        with self.probe() as probe:
            got = [probe.ask("listed", **case) for case in cases]
        return list(zip(want, got))

    def layout(self, name: str) -> Path:
        root = self.scratch / name
        for folder in ("cwd", "path", "childpath", "path/sub", "cwd/sub", "with space"):
            (root / folder).mkdir(parents=True, exist_ok=True)
        return root

    def test_the_program_found_is_the_one_popen_finds(self):
        root = self.layout("lookup")
        cwd, path = root / "cwd", root / "path"
        for copy in (cwd / "carpick.exe", path / "carpick.exe", root / "childpath" / "onlychild.exe",
                     path / "sub" / "rel.exe", cwd / "noext", cwd / "noext.exe", cwd / "dotted.bin", cwd / "bare2",
                     path / "sub" / "both.exe", cwd / "sub" / "both.exe"):
            shutil.copy(self.report, copy)
        system = os.environ.get("SystemRoot", r"C:\Windows")
        parent_path = "%s;%s\\System32;%s" % (path, system, system)
        plain = {"PATH": parent_path, "NoDefaultCurrentDirectoryInExePath": None}
        no_current = {"PATH": parent_path, "NoDefaultCurrentDirectoryInExePath": "1"}
        child_env = [[name, value] for name, value in os.environ.items() if name.upper() != "PATH"]
        child_env.append(["PATH", str(root / "childpath")])
        cases = []
        for argv0, parent_env, env, folder in (
                ("carpick", plain, None, None),
                ("carpick", no_current, None, None),
                ("onlychild", plain, child_env, None),
                (r"sub\rel.exe", plain, None, None),
                (r"sub\both.exe", plain, None, None),
                (r"sub\both.exe", no_current, None, None),
                (str(cwd / "noext"), plain, None, None),
                ("dotted.bin", plain, None, None),
                ("bare2", plain, None, None),
                ("noext", plain, None, None),
                (r"C:\car-spawnfix2-no-such-folder\a.exe", plain, None, None),
                ("car-spawnfix2-no-such-program", plain, None, None),
                (str(self.report), plain, None, r"C:\car-spawnfix2-no-such-folder"),
                (str(self.report), plain, None, str(root / "with space"))):
            case = {"argv": [argv0, "a"], "parent_cwd": str(cwd), "parent_env": parent_env, "env": env,
                    "streams": ["null", "piped", "null"]}
            if folder:
                case["cwd"] = folder
            cases.append(case)
        pairs = self.both(cases)
        found = 0
        for case, (want, got) in zip(cases, pairs):
            want, got = said(want), said(got)
            self.assertEqual(got.get("where"), want.get("where"), case)
            self.assertEqual(got.get("error"), want.get("error"), case)
            self.assertEqual(got, want, case)
            found += "where" in want
        self.assertGreaterEqual(found, 8, "most cases start a program")
        self.assertEqual(said(pairs[0][0])["where"], str(cwd / "carpick.exe"), "the current folder, as Popen searches")
        self.assertEqual(said(pairs[2][0]).get("error"), 2, "never the child's PATH")
        RECORD.append("spawnfix2 lookup: %d cases, the same file or the same Windows error" % len(cases))

    def test_the_command_line_is_the_one_popen_writes(self):
        root = self.layout("line")
        spaced = root / "with space" / "report.exe"
        shutil.copy(self.report, spaced)
        arguments = ["plain", "two words", "", 'quote " inside', "back\\slash\\", '\\\\"\\', "탭\tand 한국어", "%PATH%",
                     "a&b", "^caret", "x=y,z", "-", "--message=- keep going"]
        cases = []
        for program in (str(self.report), str(spaced)):
            for argv in ([program], [program] + arguments, [program, ""], [program, "a b", "c"]):
                cases.append({"argv": argv, "streams": ["null", "piped", "null"]})
        for (want, got), case in zip(self.both(cases), cases):
            self.assertEqual(said(got)["line"], said(want)["line"], case)
            self.assertEqual(said(got)["code"], 7)
        # .NET's form against .NET itself: the program trimmed and quoted, then the tail as written.
        from subprocess import list2cmdline
        with self.probe() as probe:
            for program in (str(self.report), str(spaced), " %s " % self.report):
                for rest in ([], ["a b", "c"], arguments):
                    tail = list2cmdline(rest)
                    dotnet = subprocess.run([str(self.bin / "start.exe"), program, tail], capture_output=True,
                                            creationflags=NO_WINDOW, timeout=120)
                    got = probe.ask("listed", argv=[program] + rest, quoted=True, streams=["piped", "piped", "piped"])
                    self.assertEqual(said(got)["line"], said({"stdout": dotnet.stdout.decode("utf-8"),
                                                              "code": dotnet.returncode})["line"], (program, rest))
        RECORD.append("spawnfix2 line: %d Popen lines and 9 .NET Process.Start lines equal" % len(cases))

    def test_a_script_runs_as_popen_runs_it(self):
        root = self.layout("script")
        cases = []
        for folder in (root / "cwd", root / "with space"):
            for name in ("say.cmd", "say.bat"):
                script = folder / name
                script.write_bytes(b"@echo off\r\necho [%0] [%1] [%*]\r\nexit /b 4\r\n")
                for rest in ([], ["one", "two words", "x=y,z"], ["a&echo injected"], ['"quoted"', "%CAR_SPAWNFIX2_UNSET%x"]):
                    cases.append({"argv": [str(script)] + rest, "streams": ["null", "piped", "piped"],
                                  "parent_env": {"NoDefaultCurrentDirectoryInExePath": "1"}})
        for (want, got), case in zip(self.both(cases), cases):
            self.assertEqual(got, want, case)
        RECORD.append("spawnfix2 scripts: %d .cmd/.bat starts, the same output and code" % len(cases))

    def test_the_environment_block_is_the_one_winapi_writes(self):
        """REVIEW-int15a n2: names ordered and merged without regard to case as CompareStringOrdinal folds them, every
        letter Windows has a capital for."""
        system = os.environ.get("SystemRoot", r"C:\Windows")
        sets = [[["é", "1"], ["É", "2"]], [["É", "2"], ["é", "1"]],
                [["ä", "a"], ["B", "b"], ["Ä", "A"], ["a", "x"], ["Z", "z"], ["ǅ", "dz1"], ["ǆ", "dz2"], ["Ǆ", "dz3"]],
                [["ß", "s"], ["SS", "t"], ["ẞ", "u"]], [["ı", "i1"], ["I", "i2"], ["i", "i3"], ["İ", "i4"]],
                [["Ω", "o"], ["ω", "w"], ["Ω", "ohm"]], [["_", "u"], ["a", "a"], ["[", "b"]],
                [["Path", "p1"], ["PATH", "p2"], ["path", "p3"]], [["Path", "p1"], ["PATH", "p2"], ["Path", "p3"]],
                [["Ꭰ", "cherokee"], ["ꭰ", "small"]],
                [["Ａ", "wide"], ["ａ", "small wide"]], [["Σ", "1"], ["σ", "2"], ["ς", "3"]], [["Ⅷ", "8"], ["ⅷ", "viii"]]]
        cases = [{"argv": [str(self.bin / "envdump.exe")], "env": [["SystemRoot", system]] + pairs,
                  "streams": ["null", "piped", "null"]} for pairs in sets]
        for (want, got), case in zip(self.both(cases), cases):
            self.assertEqual(got, want, case["env"])
        RECORD.append("spawnfix2 environment: %d blocks with names differing in case, the same order and merge" % len(sets))

    def test_the_nul_streams_are_popen_s_one_nul(self):
        cases = [{"argv": [str(self.report)], "streams": streams}
                 for streams in (["null", "piped", "null"], ["null", "null", "null"], ["piped", "piped", "null"],
                                 ["null", "piped", "piped"])]
        # A report whose standard output is NUL answers in a file.
        for n, case in enumerate(cases):
            case["env"] = [[name, value] for name, value in os.environ.items()] + [
                ["CAR_REPORT_TO", str(self.scratch / ("nul-%d-{side}.txt" % n))]]
        want_cases = json.loads(json.dumps(cases).replace("{side}", "py"))
        got_cases = json.loads(json.dumps(cases).replace("{side}", "rs"))
        ref(POPEN, {"cases": want_cases}, self.profile)
        with self.probe() as probe:
            for case in got_cases:
                probe.ask("listed", **case)
        for n, case in enumerate(cases):
            want = said({"stdout": (self.scratch / ("nul-%d-py.txt" % n)).read_text(encoding="utf-8"), "code": 7})
            got = said({"stdout": (self.scratch / ("nul-%d-rs.txt" % n)).read_text(encoding="utf-8"), "code": 7})
            for each in (want, got):
                each.pop("line")
                each.pop("where")
            self.assertEqual(got, want, case["streams"])
        RECORD.append("spawnfix2 NUL: 4 stream mixes, the same handles (one NUL, read and write)")

    def test_a_parent_with_no_standard_handle_hands_what_popen_hands(self):
        folder = self.scratch / "parentless"
        folder.mkdir()
        for streams in (["inherit", "piped", "inherit"], ["inherit", "piped", "null"], ["null", "inherit", "inherit"]):
            answers = {}
            for side in ("py", "rs"):
                to = folder / ("%s-%s.txt" % ("-".join(streams), side))
                case = {"argv": [str(self.report)], "streams": streams,
                        "env": [[name, value] for name, value in os.environ.items()] + [["CAR_REPORT_TO", str(to)]]}
                if side == "py":
                    ref(PARENTLESS, {"folder": str(folder), "case": case}, self.profile)
                else:
                    with self.probe() as probe:
                        probe.ask("listed_parentless", **case)
                deadline = time.monotonic() + 120
                while not to.is_file():
                    self.assertLess(time.monotonic(), deadline, "%s %s: no report" % (side, streams))
                    time.sleep(0.1)
                answers[side] = said({"stdout": to.read_text(encoding="utf-8"), "code": 7})
                answers[side].pop("line")
                answers[side].pop("where")
            self.assertEqual(answers["rs"], answers["py"], streams)
            if streams[0] == "inherit":
                self.assertEqual((answers["py"]["in"], answers["py"]["read_in"]), ("pipe", "eof"))
        RECORD.append("spawnfix2 parentless: 3 stream mixes from a detached parent, the same handles")


if __name__ == "__main__":
    unittest.main()
