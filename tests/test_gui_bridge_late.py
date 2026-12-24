"""v0.6.28: the open Dashboard keeps a helper that is only late, and says why when it replaces one.

On 2026-12-18 the open Dashboard replaced its long-lived helper (`bridge serve`) four times in one night. The recorders' numbers
(a sample every 10 s) show each helper alive and working slowly, its request past the 30 s limit; the one-shot call started
beside the new helper went past its own 60 s too. Nothing said why. Now (src/gui/Dashboard.cs, PersistentBridge):

* a helper that is alive is kept, and the read that asked takes its answer when it comes; nothing else is started for it;
* a dead one is replaced, and every replacement and late answer leaves a line in errors.log: the reason, the command's name
  and the time - no argument, no answer, no path;
* a late answer is never given to another question, nor to the same one asked after an action;
* an action is sent once, whatever became of the helper;
* the answers are read on a thread of the helper's own, so as many reads as processors at once do not wait for each other
  (proof: 7 reads on 4 processors took 4 s).

The window's own sources are compiled with a probe that runs PersistentBridge alone, on short limits, against a stand-in core
this test compiles (tests/corestandin.py). No window is made, nothing of an installation is read, and no Codex is started.
"""
from __future__ import annotations

import ctypes
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
import unittest

import corestandin
import guiscan
from test_gui_v0611_access import CSC, NO_WINDOW

ROOT = Path(__file__).resolve().parents[1]

# The stand-in: says its start and every command it was given (CAR_FAKE_LOG), and answers as the argument asks - after `ms`,
# eight seconds later if it is the first (`slow first`), not at all (`die`), with no JSON (`garbage`), or with another request's id (`wrong`).
FAKE = r"""
using System;
using System.IO;
using System.Text.RegularExpressions;
using System.Threading;
static class Fake {
    static void Say(string text) {
        string said = Environment.GetEnvironmentVariable("CAR_FAKE_LOG");
        for (int i = 0; i < 100; i++) {
            try { File.AppendAllText(said, text + "\n"); return; }
            catch (IOException) { Thread.Sleep(10); }
        }
    }
    static int Main(string[] args) {
        if (Array.IndexOf(args, "serve") < 0) {
            Say("once " + args[3]);
            if (Array.IndexOf(args, "-") >= 0) Console.In.ReadToEnd();
            Console.Out.Write("{\"ok\":true,\"by\":\"once\"}");
            return 0;
        }
        Say("start");
        string line;
        int count = 0;
        while ((line = Console.In.ReadLine()) != null) {
            int id = int.Parse(Regex.Match(line, "\"id\":(\\d+)").Groups[1].Value);
            string name = Regex.Match(line, "\"command\":\"([a-z-]+)\"").Groups[1].Value;
            string mark = Regex.Match(line, "\"mark\":\"([a-z]*)\"").Groups[1].Value;
            Match ms = Regex.Match(line, "\"ms\":(\\d+)");
            Say("serve " + name);
            count++;
            if (ms.Success) Thread.Sleep(int.Parse(ms.Groups[1].Value));
            if (count == 1 && line.Contains("\"slow first\"")) Thread.Sleep(8000);
            if (line.Contains("\"die\"")) return 0;
            if (line.Contains("\"garbage\"")) { Console.Out.Write("nothing anyone can read\n"); Console.Out.Flush(); continue; }
            if (line.Contains("\"wrong\"")) id += 40;
            Console.Out.Write("{\"id\": " + id + ", \"reply\": {\"ok\": true, \"by\": \"serve\", \"said\": \"" + name + "\", \"mark\": \"" +
                              mark + "\", \"count\": " + count + "}}\n");
            Console.Out.Flush();
        }
        return 0;
    }
}
"""

PROBE = r"""
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Text;
using System.Threading;

namespace CodexAutoResume
{
    internal static class BridgeProbe
    {
        private static string home, log;
        private static PersistentBridge bridge;
        private static readonly StringBuilder lines = new StringBuilder();

        private static void Limits(int reply, int late, int silent)
        {
            PersistentBridge.ReplyMilliseconds = reply;
            PersistentBridge.LateMilliseconds = late;
            PersistentBridge.SilentMilliseconds = silent;
        }

        private static void Scene(string name)
        {
            lines.Append("== ").Append(name).Append('\n');
            log = Path.Combine(home, name + ".log");
            Environment.SetEnvironmentVariable("CAR_FAKE_LOG", log);
            string errors = Path.Combine(home, "logs", "errors.log");
            if (File.Exists(errors)) File.Delete(errors);
            Limits(30000, 60000, 300000);
            bridge = new PersistentBridge(home, new Bridge(home));
            UiFaults.Follow(home, bridge);
        }

        private static string Answer(string command, string argument, bool advanced = false, bool action = false)
        {
            var took = Stopwatch.StartNew();
            string said;
            try
            {
                Dictionary<string, object> reply = advanced ? bridge.CallAdvanced(command, argument, action) : bridge.Call(command, argument);
                object by, name, mark, count, code;
                reply.TryGetValue("by", out by); reply.TryGetValue("said", out name); reply.TryGetValue("mark", out mark);
                reply.TryGetValue("count", out count); reply.TryGetValue("error_code", out code);
                said = by + "|" + name + "|" + mark + "|" + (count == null ? "" : ((double)count).ToString("0", CultureInfo.InvariantCulture)) + "|" + code;
            }
            catch (Exception error) { said = error.GetType().Name; }
            return said + "|" + took.ElapsedMilliseconds;
        }

        private static void Ask(string command, string argument, bool advanced = false, bool action = false)
        {
            lines.Append("answer ").Append(Answer(command, argument, advanced, action)).Append('\n');
        }

        private static void Done()
        {
            var stopping = Stopwatch.StartNew();
            bridge.Stop();
            lines.Append("stop ").Append(stopping.ElapsedMilliseconds).Append('\n');
            Thread.Sleep(100);
            foreach (string line in File.Exists(log) ? File.ReadAllLines(log) : new string[0]) lines.Append("log ").Append(line).Append('\n');
            string errors = Path.Combine(home, "logs", "errors.log");
            foreach (string line in File.Exists(errors) ? File.ReadAllLines(errors) : new string[0]) lines.Append("record ").Append(line).Append('\n');
        }

        // Each call in turn on one thread, as many threads as calls: a worker of the pool for none of them.
        private static Thread Beside(string command, string argument, string[] into)
        {
            var thread = new Thread(delegate() { into[0] = Answer(command, argument); });
            thread.Start();
            return thread;
        }

        private static bool Replaced()
        {
            string errors = Path.Combine(home, "logs", "errors.log");
            return File.Exists(errors) && File.ReadAllText(errors).Contains(" was replaced: ");
        }

        private static void Until(string line)
        {
            var clock = Stopwatch.StartNew();
            while (clock.ElapsedMilliseconds < 20000)
            {
                try { if (File.Exists(log) && Array.IndexOf(File.ReadAllLines(log), line) >= 0) return; }
                catch (IOException) { }
                Thread.Sleep(5);
            }
            throw new TimeoutException(line);
        }

        private static int Main(string[] args)
        {
            if (args.Length != 2 || (args[0] != "late" && args[0] != "cores" && args[0] != "four" && args[0] != "parse" && args[0] != "asleep")) return 64;
            home = args[1];
            if (args[0] == "four") return OnFour();
            if (args[0] == "asleep")
            {
                Scene("asleep");
                Limits(6000, 20000, 6500);
                Ask("dashboard", "{\"ms\":10000,\"mark\":\"a\"}");
                Done();
                Console.Out.Write(lines.ToString());
                return 0;
            }
            if (args[0] == "parse") { Parse(); Console.Out.Write(lines.ToString()); return 0; }
            if (args[0] == "cores") { Cores(); Console.Out.Write(lines.ToString()); return 0; }

            Scene("kept");
            Limits(300, 20000, 300000);
            Ask("status", "{\"ms\":1500,\"mark\":\"a\"}");
            Ask("status", "{\"mark\":\"b\"}");
            Done();

            Scene("dead");
            Ask("status", "{\"die\":1}");
            Ask("status", "{\"mark\":\"b\"}");
            Done();

            Scene("action-lost");
            Ask("cancel-all", "{\"die\":1}");
            Ask("status", "{\"mark\":\"b\"}");
            Done();

            Scene("unreadable");
            Ask("status", "{\"garbage\":1}");
            Ask("status", "{\"wrong\":1}");
            Ask("status", "{\"mark\":\"b\"}");
            Done();

            // A PC that stands still for seconds while the window asks again and again.
            Scene("stalls");
            Limits(100, 100, 300000);
            for (int stall = 0; stall < 3; stall++)
            {
                string argument = "{\"ms\":1500,\"mark\":\"" + (char)('a' + stall) + "\"}";
                for (int i = 0; i < 40; i++)
                {
                    string said = Answer("dashboard", argument);
                    if (said.StartsWith("serve")) { lines.Append("answer ").Append(said).Append('\n'); break; }
                    if (!said.StartsWith("TimeoutException")) lines.Append("answer ").Append(said).Append('\n');
                }
            }
            Done();

            // A read nobody waits for any more, then another question, the same question with another argument, and - late
            // again - the same question after an action.
            Scene("other-question");
            Limits(100, 100, 300000);
            Ask("status", "{\"ms\":1200,\"mark\":\"a\"}");
            PersistentBridge.LateMilliseconds = 20000;
            Ask("history", "{\"mark\":\"h\"}");
            PersistentBridge.LateMilliseconds = 100;
            Ask("status", "{\"ms\":1200,\"mark\":\"a\"}");
            PersistentBridge.LateMilliseconds = 20000;
            Ask("status", "{\"mark\":\"c\"}");
            Done();

            Scene("after-an-action");
            Limits(100, 100, 300000);
            // Late long enough that the action's own process has come and gone before the answer, on a busy PC too.
            Ask("status", "{\"slow first\":1,\"mark\":\"a\"}");
            Ask("cancel-all", "{}");
            PersistentBridge.LateMilliseconds = 60000;
            Ask("status", "{\"slow first\":1,\"mark\":\"a\"}");
            Done();

            // An action the helper is late with: never sent again, on either bridge.
            Scene("action-late");
            Limits(100, 100, 300000);
            Ask("rescan", "{\"ms\":1200}");
            PersistentBridge.LateMilliseconds = 20000;
            Ask("status", "{\"mark\":\"b\"}");
            Done();

            // One that never answers, though it runs: asked until it is replaced, and the new one given the time to start in.
            Scene("silent");
            Limits(100, 100, 3000);
            for (int i = 0; i < 100 && !Replaced(); i++) Answer("dashboard", "{\"ms\":60000}");
            Limits(100, 60000, 300000);
            Ask("dashboard", "{\"mark\":\"b\"}");
            Done();

            Scene("advanced");
            Limits(100, 100, 300000);
            Ask("advanced-list", "{\"ms\":1200}", true, false);
            Ask("advanced-keep-on", "{}", true, true);
            PersistentBridge.LateMilliseconds = 20000;
            Ask("advanced-list", "{\"ms\":1200}", true, false);
            Done();

            // The window closes while a call waits.
            Scene("closing");
            var waited = new string[1];
            Thread beside = Beside("dashboard", "{\"ms\":60000}", waited);
            Until("serve dashboard");
            Done();
            beside.Join(5000);
            lines.Append("answer ").Append(waited[0]).Append('\n');

            Console.Out.Write(lines.ToString());
            return 0;
        }

        // Each line of replies.txt read as the bridge reads a dashboard's answer after the one before it, and whole: one line
        // "read <same|differs|refused|...> <bytes handed out> <bytes handed out whole>" for each.
        private static void Parse()
        {
            lines.Append("== parse\n");
            var handed = (Func<long>)Delegate.CreateDelegate(typeof(Func<long>), typeof(GC).GetMethod("GetAllocatedBytesForCurrentThread",
                System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.Public));
            var reading = new PersistentBridge(home, null);
            foreach (string line in File.ReadAllLines(Path.Combine(home, "replies.txt"), new UTF8Encoding(false)))
            {
                object kept = null, whole = null;
                string keptSaid = null, wholeSaid = null;
                long start = handed();
                try { kept = reading.Envelope(line, "dashboard"); } catch (Exception error) { keptSaid = error.GetType().Name; }
                long then = handed();
                try { whole = (Dictionary<string, object>)Json.Parse(line); } catch (Exception error) { wholeSaid = error.GetType().Name; }
                long end = handed();
                if (kept != null) keptSaid = Json.Write(kept);
                if (whole != null) wholeSaid = Json.Write(whole);
                lines.Append("read ").Append(keptSaid != wholeSaid ? "differs" : whole == null ? "refused" : "same")
                     .Append(' ').Append(then - start).Append(' ').Append(end - then).Append('\n');
            }
        }

        // This program again, on four processors from its start: the pool is sized as it starts, by the processors it has then,
        // and lowering its least number of workers later does not take back the ones it may already start at once.
        private static int OnFour()
        {
            Process self = Process.GetCurrentProcess();
            self.ProcessorAffinity = (IntPtr)(self.ProcessorAffinity.ToInt64() & 15);
            var info = new ProcessStartInfo(typeof(BridgeProbe).Assembly.Location, "cores \"" + home + "\"");
            info.UseShellExecute = false;
            info.CreateNoWindow = true;
            info.RedirectStandardOutput = true;
            using (Process child = Process.Start(info))
            {
                Console.Out.Write(child.StandardOutput.ReadToEnd());
                child.WaitForExit();
                return child.ExitCode;
            }
        }

        private static void Cores()
        {
            int least, ports;
            ThreadPool.GetMinThreads(out least, out ports);
            Scene("cores");
            Ask("status", "{\"mark\":\"a\"}");
            int done = 0;
            var all = Stopwatch.StartNew();
            for (int i = 0; i < 7; i++)
                ThreadPool.QueueUserWorkItem(delegate { if (Answer("status", "{}").StartsWith("serve")) Interlocked.Increment(ref done); });
            while (Volatile.Read(ref done) < 7 && all.ElapsedMilliseconds < 30000) Thread.Sleep(5);
            lines.Append("seven ").Append(least).Append(' ').Append(done).Append(' ').Append(all.ElapsedMilliseconds).Append('\n');
            Done();
        }
    }
}
"""


def scenes(said: str) -> dict:
    found, now = {}, None
    for line in said.splitlines():
        if line.startswith("== "):
            now = found[line[3:]] = {"answer": [], "log": [], "record": [], "stop": [], "seven": [], "read": []}
        else:
            kind, _, rest = line.partition(" ")
            now[kind].append(rest)
    return found


@unittest.skipUnless(CSC.is_file(), "the window is compiled with the in-box C# compiler")
class LateTests(unittest.TestCase):
    # Every command of the core's bridge that only reads. A new command is put here or in PersistentBridge.Actions by what it does.
    READS = {"status", "settings", "describe", "defaults", "pending", "pending-all", "strings", "history", "dashboard", "plugin-copy",
             "state-access", "power-action", "detection-check", "host-app", "home-suggestion", "own-report", "timeline", "statistics",
             "preview-continuation", "compatibility", "logs", "check-setting"}

    # Never on the helper's pipe (tests/test_gui_compat.py), so in neither list.
    ONE_SHOT = {"compat-refresh"}

    @classmethod
    def setUpClass(cls):
        folder = tempfile.TemporaryDirectory(prefix="car-late-", ignore_cleanup_errors=True)
        cls.addClassCleanup(folder.cleanup)
        work = Path(folder.name).resolve()
        cls.home = work / "home"
        (cls.home / "logs").mkdir(parents=True)
        fake, probe = work / "fake.cs", work / "probe.cs"
        fake.write_text(corestandin.shimmed(FAKE), encoding="utf-8")
        probe.write_text(PROBE, encoding="utf-8")
        corestandin.place(CSC, fake, cls.home)
        cls.exe = work / "BridgeProbe.exe"
        built = subprocess.run([str(CSC), "/nologo", "/utf8output", "/target:exe", "/platform:x64", "/main:CodexAutoResume.BridgeProbe",
                                "/out:" + str(cls.exe), "/reference:System.dll", "/reference:System.Drawing.dll",
                                "/reference:System.Windows.Forms.dll", *[str(path) for path in guiscan.sources()], str(probe)],
                               capture_output=True, encoding="utf-8", errors="replace", timeout=300, creationflags=NO_WINDOW)
        if built.returncode:
            raise AssertionError(built.stdout[-3000:])

    _scenes = None

    @property
    def scenes(self):
        """What each scene said; the probe runs once, for the first test that asks."""
        if LateTests._scenes is None:
            LateTests._scenes = scenes(self.run_probe("late"))
        return LateTests._scenes

    @classmethod
    def run_probe(cls, what: str) -> str:
        done = subprocess.run([str(cls.exe), what, str(cls.home)], stdin=subprocess.DEVNULL, capture_output=True, encoding="utf-8",
                              errors="replace", timeout=240, creationflags=NO_WINDOW)
        if done.returncode:
            raise AssertionError("the probe ended with %d\n%s\n%s" % (done.returncode, done.stdout[-2000:], done.stderr[-2000:]))
        return done.stdout

    def answers(self, scene):
        """Each answer without the time it took."""
        return [one.rpartition("|")[0] for one in self.scenes[scene]["answer"]]

    def records(self, scene):
        """Each line of errors.log as what it says: its time and its seconds taken off."""
        found = []
        for line in self.scenes[scene]["record"]:
            match = re.fullmatch(r"\[\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\] the window: the helper \(bridge serve\) (.*)", line)
            self.assertTrue(match, line)
            found.append(re.sub(r", \d+\.\d s\)$", ", S s)", match.group(1)))
        return found

    def test_a_helper_that_is_only_late_is_kept_and_its_answer_used(self):
        self.assertEqual(self.answers("kept"), ["serve|status|a|1|", "serve|status|b|2|"])
        self.assertEqual(self.scenes["kept"]["log"], ["start", "serve status", "serve status"], "one helper, nothing beside it")
        self.assertEqual(self.records("kept"), ["answered late and was kept (status, S s)"])

    def test_a_dead_helper_is_replaced_and_the_reason_recorded(self):
        self.assertEqual(self.answers("dead"), ["once||||", "serve|status|b|1|"])
        self.assertEqual(self.scenes["dead"]["log"], ["start", "serve status", "once status", "start", "serve status"])
        self.assertEqual(self.records("dead"), ["was replaced: closed (status, S s)"])

    def test_an_answer_that_cannot_be_read_replaces_it_and_says_so(self):
        self.assertEqual(self.answers("unreadable"), ["once||||", "once||||", "serve|status|b|1|"])
        self.assertEqual(self.records("unreadable"), ["was replaced: unreadable (status, S s)"] * 2,
                         "no JSON, and an answer to another request's id")

    def test_stalls_start_no_process_after_process(self):
        log = self.scenes["stalls"]["log"]
        self.assertEqual(log, ["start"] + ["serve dashboard"] * len(log[1:]), "one helper through three stalls, no one-shot beside it")
        self.assertEqual([one.split("|")[:3] for one in self.answers("stalls")], [["serve", "dashboard", mark] for mark in "abc"],
                         "and each late answer taken up by the same question")
        self.assertLessEqual(len(log[1:]), 6, "a question the helper still has is not asked again and again")
        self.assertIn("is late and was kept (dashboard, S s)", self.records("stalls"))

    def test_a_late_answer_never_reaches_another_question(self):
        self.assertEqual(self.answers("other-question"), ["TimeoutException", "serve|history|h|2|", "TimeoutException", "serve|status|c|4|"])
        self.assertEqual(self.scenes["other-question"]["log"], ["start", "serve status", "serve history", "serve status", "serve status"])

    def test_a_read_asked_before_an_action_is_not_taken_up_after_it(self):
        self.assertEqual(self.answers("after-an-action"), ["TimeoutException", "once||||", "serve|status|a|2|"],
                         "the action goes by the one-shot bridge at once, and the read is asked anew")
        # The one-shot process beside it may say its line before a helper slow to start says its first.
        self.assertEqual(sorted(self.scenes["after-an-action"]["log"]), ["once cancel-all", "serve status", "serve status", "start"])

    def test_an_action_is_sent_once(self):
        for scene, command, first in (("action-lost", "cancel-all", "InvalidOperationException"), ("action-late", "rescan", "TimeoutException")):
            with self.subTest(scene):
                self.assertEqual(self.answers(scene)[0].split("|")[0], first)
                self.assertEqual([line for line in self.scenes[scene]["log"] if line.endswith(command)], ["serve " + command])
                self.assertTrue(self.answers(scene)[1].startswith("serve|status|b|"), self.answers(scene))

    def test_one_that_never_answers_is_replaced_once_in_its_time(self):
        self.assertEqual([line for line in self.scenes["silent"]["log"] if line.startswith("once")], [])
        self.assertEqual(self.scenes["silent"]["log"].count("start"), 2, "the silent one and the one after it")
        self.assertEqual(self.records("silent").count("was replaced: timeout (dashboard, S s)"), 1, self.scenes["silent"]["record"])
        self.assertEqual(self.answers("silent"), ["serve|dashboard|b|1|"], "which answers the next question")

    def test_the_edition_s_calls_keep_a_late_helper_too_and_never_go_one_shot(self):
        self.assertEqual(self.answers("advanced"), ["||||reconnecting", "||||reconnecting", "serve|advanced-list||1|"])
        self.assertEqual(self.scenes["advanced"]["log"], ["start", "serve advanced-list"], "the click was not carried, and the page is told so")

    def test_the_window_s_close_waits_for_no_call(self):
        self.assertLess(int(self.scenes["closing"]["stop"][0]), 1500)
        self.assertEqual(self.answers("closing"), ["ObjectDisposedException"])
        self.assertEqual(self.scenes["closing"]["log"], ["start", "serve dashboard"])

    def test_a_pc_that_slept_while_a_call_waited_keeps_its_helper(self):
        """The window is held still for seven seconds - its clocks go on, as they do in a sleep - past both limits, and its helper
        answers three seconds after. Fails with the time waited read from a clock: the helper is taken for a silent one and replaced."""
        log = self.home / "asleep.log"
        probe = subprocess.Popen([str(self.exe), "asleep", str(self.home)], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                 encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
        try:
            until = time.monotonic() + 60
            while not (log.is_file() and "serve dashboard" in log.read_text(encoding="utf-8")):
                self.assertIsNone(probe.poll(), "the probe ended")
                self.assertLess(time.monotonic(), until)
                time.sleep(0.01)
            handle = ctypes.c_void_p(int(probe._handle))
            self.assertEqual(ctypes.windll.ntdll.NtSuspendProcess(handle), 0)
            try:
                time.sleep(7)
            finally:
                ctypes.windll.ntdll.NtResumeProcess(handle)
            said, _ = probe.communicate(timeout=60)
        finally:
            if probe.poll() is None:
                probe.kill()
            probe.stdout.close()
        scene = scenes(said)["asleep"]
        self.assertEqual(scene["log"], ["start", "serve dashboard"])
        self.assertTrue(scene["answer"][0].startswith("serve|dashboard|a|1|"), scene)
        self.assertFalse([line for line in scene["record"] if "replaced" in line], scene["record"])

    def test_a_record_holds_no_argument_and_no_path(self):
        for name, scene in self.scenes.items():
            for line in scene["record"]:
                with self.subTest(name, line=line):
                    self.assertNotRegex(line, r"mark|[\\/{}]")

    def test_seven_reads_at_once_on_four_processors_wait_for_no_new_worker(self):
        """Fails with the answers awaited on one pool worker and read on another: 4 s (the pool adds one or two a second)."""
        least, done, took = scenes(self.run_probe("four"))["cores"]["seven"][0].split()
        self.assertLessEqual(int(least), 4, "the pool was sized for more processors than the scene is about")
        self.assertEqual(done, "7")
        self.assertLess(int(took), 2000)

    def test_a_dashboard_answer_read_by_its_changes_is_the_answer(self):
        """v0.6.28: a member whose text is what it was is not read again (PersistentBridge.Envelope). Whatever changed, and
        however a line is laid out or cut, what comes of it is what reading the whole line gives."""
        row = {"name": 'a "quoted" {name}, [with] \\ and 한국어 \n', "at": 1.5, "due": None, "on": True, "gates": {"usage": ["PASS", "ok"], "none": []}}
        reply = {"ok": True, "status": {"watcher": {"last_tick_at": 100.0, "engine_state": "ok"}, "text": "}]\\"},
                 "pending": [dict(row, id=i) for i in range(30)], "history": [dict(row, id=-i) for i in range(30)], "week": {}, "none": None}
        ticked = [dict(reply, status=dict(reply["status"], watcher={"last_tick_at": 100.0 + i})) for i in range(4)]
        fewer = dict(reply, pending=reply["pending"][1:])
        replies = [reply, reply, *ticked, fewer, reply, dict(reversed(list(reply.items()))), {"ok": False, "error": "x"}, reply, {}, reply]
        lines = [json.dumps({"id": i, "reply": one}, ensure_ascii=bool(i % 2)) for i, one in enumerate(replies)]
        lines += [json.dumps({"id": i, "reply": one}, ensure_ascii=False, separators=(",", ":")) for i, one in enumerate(replies)]
        good = lines[0]
        odd = [good + " ", good + "x", " " + good, good.replace('", "', '" , "'), '{"reply": {"ok": true}, "id": 3}', '{"id": 3, "reply": null}',
               '{"id": 3, "reply": [1, 2]}', '{"id": 3}', "{}", "[]", "3", "", '{"id": 3, "reply": {"ok": true, "ok": false}}',
               '{"id": 3, "reply": {"a": 1,}}', '{"id": 3, "reply": {"a" 1}}', '{"id": 3, "reply": {"a": tru}}', '{"id": 3 "reply": {}}',
               '{"id": 3, "reply": {"a": [1, 2}}', '{"id": 3, "reply": {"a": {"b": 1]}}', *[good[:cut] for cut in range(1, len(good), 611)]]
        for one in odd:
            lines += [one, good]
        (self.home / "replies.txt").write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
        read = [one.split() for one in scenes(self.run_probe("parse"))["parse"]["read"]]
        self.assertEqual(len(read), len(lines))
        self.assertEqual([(lines[i][:120], one) for i, one in enumerate(read) if one[0] == "differs"], [])
        self.assertIn("refused", [one[0] for one in read])
        # Two of the second layout's: only the time of the last look is another, as in a refresh that says nothing new.
        refresh = len(replies) + 4
        _said, kept, whole = read[refresh]
        print("\na dashboard answer of %d characters with only its status changed: %s bytes read, %s whole" % (len(lines[refresh]), kept, whole), file=sys.stderr)
        self.assertLess(int(kept) * 4, int(whole))

    def test_every_command_of_the_bridge_is_a_read_or_an_action(self):
        core = (ROOT / "src/rust/crates/car-control/src/bridge.rs").read_text(encoding="utf-8")
        commands = []
        for name in ("PLAIN", "WITH_ARGUMENT"):
            listed = re.search(r"pub const %s: &\[&str\] = &\[(.*?)\];" % name, core, re.S).group(1)
            commands += re.findall(r'"([a-z-]+)"', listed)
        self.assertGreater(len(commands), 40)
        bridge = guiscan.type_body("PersistentBridge")
        actions = re.findall(r'"([a-z-]+)"', re.search(r"string\[\] Actions =\s*\{(.*?)\};", bridge, re.S).group(1))
        self.assertEqual(sorted(actions + [*self.READS, *self.ONE_SHOT]), sorted(commands), "each command once, in one list")


if __name__ == "__main__":
    unittest.main()
