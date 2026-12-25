// The watcher host's shell as its Main wires it, driven without a window (seat stdfix; tests/rustdiff/diffs_stdfix_host.py).
//
// Compiled with every file of src/gui/host.sources and `-main:CodexAutoResume.HostShellProbe`, so HostMain.Main is not the
// entry point but every other method is the product's own:
//
//   note <ops.json>        each {"op": "note"|"complain", "home", "text"} in order: HostMain.Note / HostMain.Complain
//                          (the launcher's _note and _complain, REVIEW-std F2).
//   log <home> <job.json>  the surfaces' log line through the product's wiring (REVIEW-std F1): HostMain.Load of this
//                          program's own folder, `before` logged through HostMain.MakeSurfaces before car_start, then
//                          car_start as Main makes it (`--home <home> run`), the watcher's "watcher started" waited for,
//                          `during` logged through a second MakeSurfaces and the `sentinel` last, the sentinel waited
//                          for in logs\auto-resume.log, then car_stop and the events pulled until "ended".
//
// No surface is started (HostSurfaces.Start is never called), so nothing is drawn; the scratch home's settings say
// show_tray false, so the core sends no "surfaces" event either. Exit 0 when every step answered, else 1 with the reason
// on stderr.
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Threading;

namespace CodexAutoResume
{
    internal static class HostShellProbe
    {
        private static int Main(string[] args)
        {
            try
            {
                if (args.Length == 2 && args[0] == "note") return Notes(args[1]);
                if (args.Length == 3 && args[0] == "log") return Logs(args[1], args[2]);
                Console.Error.WriteLine("usage: note <ops.json> | log <home> <job.json>");
                return 2;
            }
            catch (Exception exc)
            {
                Console.Error.WriteLine(exc.ToString());
                return 1;
            }
        }

        private static object Read(string path)
        {
            return Json.Parse(new UTF8Encoding(false).GetString(File.ReadAllBytes(path)));
        }

        private static int Notes(string path)
        {
            foreach (object each in (List<object>)Read(path))
            {
                var op = (Dictionary<string, object>)each;
                string home = (string)op["home"], text = (string)op["text"];
                if ((string)op["op"] == "note") HostMain.Note(home, text);
                else HostMain.Complain(home, text);
            }
            return 0;
        }

        private static List<string> Texts(Dictionary<string, object> job, string key)
        {
            var found = new List<string>();
            foreach (object each in (List<object>)job[key]) found.Add((string)each);
            return found;
        }

        private static string MainLog(string home)
        {
            string path = Path.Combine(home, "logs", "auto-resume.log");
            if (!File.Exists(path)) return "";
            using (var stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
            using (var reader = new StreamReader(stream, new UTF8Encoding(false)))
            {
                return reader.ReadToEnd();
            }
        }

        private static bool WaitFor(string home, string text, int seconds)
        {
            DateTime until = DateTime.UtcNow.AddSeconds(seconds);
            while (DateTime.UtcNow < until)
            {
                if (MainLog(home).Contains(text)) return true;
                Thread.Sleep(200);
            }
            return false;
        }

        private static int Logs(string home, string jobPath)
        {
            var job = (Dictionary<string, object>)Read(jobPath);
            string image = HostMain.ImagePath();
            string loaded = HostMain.Load(Path.GetDirectoryName(image));
            if (loaded != null) throw new InvalidOperationException("the core did not load: " + loaded);
            HostSurfaces before = HostMain.MakeSurfaces(home);
            foreach (string text in Texts(job, "before")) before.Log(text);
            Thread.Sleep(1500);
            string reply = HostCore.Start(HostMain.StartRequest(new[] { "--home", home, "run" }, image));
            string refusal = HostMain.Refusal(reply);
            if (refusal != null) throw new InvalidOperationException(refusal);
            if (!WaitFor(home, "watcher started (pid", 90)) throw new InvalidOperationException("the watcher never started");
            HostSurfaces surfaces = HostMain.MakeSurfaces(home);
            foreach (string text in Texts(job, "during")) surfaces.Log(text);
            string sentinel = (string)job["sentinel"];
            surfaces.Log(sentinel);
            bool arrived = WaitFor(home, sentinel, 60);
            HostCore.Stop();
            DateTime until = DateTime.UtcNow.AddSeconds(90);
            bool ended = false;
            while (!ended && DateTime.UtcNow < until)
            {
                string found = HostCore.NextEvent(500);
                var kind = found == null ? null : Json.Parse(found) as Dictionary<string, object>;
                object name;
                ended = kind != null && kind.TryGetValue("kind", out name) && (name as string) == HostEvents.Ended;
            }
            if (!arrived) throw new InvalidOperationException("the sentinel never reached auto-resume.log");
            if (!ended) throw new InvalidOperationException("the core never said ended");
            return 0;
        }
    }
}
