r"""v0.6.27 final (seat hdr2): a list's column-header band is never black, through real page switches.

The beta.6 live check (V8b SK1 and SK3, after seats sk1, sk1b and skhdr): History's column header, now and then Pending's,
black across the list for a frame - up to 1.5 s once, over the skeleton and then over the rows - during the load and
after it, light, dark and mirrored, never the rows under it. Read back here from the window's own surface at the end of
each page switch's composited pass (SettingsForm.PaintAtOnce) and on every turn after, before the fix: the band 100% black
at the end of the pass in 10 of 27 switches to History or Pending, across the three runs, during the load and after it.
In every one the pass painted the list alone (SoftList.PaintOwn, its rows and its header drawn into its buffer, the
header made to wait no more): the paint was begun with the list's children unclipped (WS_CLIPCHILDREN off) so that it
could draw the header's place, but the style was put back as soon as the paint had begun, before the buffer was put
down, and the header's place reached the surface black; the header itself was painted only on the window's next free
turn, after the pass.

Now the style is put back once the paint has ended (SoftList.EndPaintWithChildren): 0 of 27. And the list makes its header
wait again once its own paint is over (SoftList.OweHeader), the header's own paints are answered by the list
(SoftList.HeaderPaint: its ground, then its columns, buffered), and a paint of it asked for inside the list's own is made
to wait no more there and again after it.

The real window, cloaked, its snapshot answered from the pictures' pinned answers, History's rows made many (a scroll bar)
or few. Switches while the Dashboard loads (History, then Pending, then History again, each list's skeleton on screen),
the rows let in on History, then after the load Pending -> History and back, with History's rows changed while out of sight,
the rows changed while History shows, and every page made ready ahead. Each switch's paints are
hooked (which window, nested in which, inside the pass or not); each list's header band and body are read back from the
window's own surface (its window DC: no screen capture) at the end of the pass and on every turn after. Light, dark and
Arabic (mirrored); the header paints' trace (CODEX_AR_HEADER_TRACE) set for dark and Arabic and unset for light.

GUI test module (it shows a window, cloaked): run on its own, through gui_lock.sh.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
for _path in (str(ROOT / "src"), str(ROOT / "scripts" / "build"), str(ROOT / "tests")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

import guiscan  # noqa: E402

CSC = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET" / "Framework64" / "v4.0.30319" / "csc.exe"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
TRACE = "CODEX_AR_HEADER_TRACE"


PROBE = r"""
using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;

namespace CodexAutoResume
{
    internal static class HeaderBandProbe
    {
        [STAThread]
        internal static int Main(string[] argv)
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.SetUnhandledExceptionMode(UnhandledExceptionMode.ThrowException);
            try { return SettingsForm.HeaderBandRun(argv[0], argv[1], argv[2], argv[3]); }
            catch (Exception e) { File.WriteAllText(argv[1], "{\"error\":" + Json.Write(e.ToString()) + "}"); return 3; }
        }
    }

    internal sealed partial class SettingsForm
    {
        [DllImport("user32.dll", EntryPoint = "ShowWindow")] private static extern bool HbShow(IntPtr h, int command);
        [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")] private static extern IntPtr HbGetLong(IntPtr h, int index);
        [DllImport("user32.dll", EntryPoint = "SetWindowLongPtrW")] private static extern IntPtr HbSetLong(IntPtr h, int index, IntPtr value);
        [DllImport("user32.dll", EntryPoint = "GetParent")] private static extern IntPtr HbParent(IntPtr h);
        private delegate IntPtr HbProc(int code, IntPtr w, IntPtr l);
        [DllImport("user32.dll", EntryPoint = "SetWindowsHookExW")] private static extern IntPtr HbHook(int id, HbProc proc, IntPtr module, uint thread);
        [DllImport("user32.dll", EntryPoint = "UnhookWindowsHookEx")] private static extern bool HbUnhook(IntPtr hook);
        [DllImport("user32.dll", EntryPoint = "CallNextHookEx")] private static extern IntPtr HbNext(IntPtr hook, int code, IntPtr w, IntPtr l);
        [DllImport("kernel32.dll", EntryPoint = "GetCurrentThreadId")] private static extern uint HbThread();
        [StructLayout(LayoutKind.Sequential)] private struct HbSent { public IntPtr LParam, WParam; public uint Message; public IntPtr Window; }
        [StructLayout(LayoutKind.Sequential)] private struct HbSentRet { public IntPtr Result, LParam, WParam; public uint Message; public IntPtr Window; }
        [DllImport("dwmapi.dll", EntryPoint = "DwmSetWindowAttribute")] private static extern int HbCloak(IntPtr h, int attribute, ref int value, int size);
        [DllImport("user32.dll", EntryPoint = "SetWindowPos")] private static extern bool HbPlace(IntPtr h, IntPtr after, int x, int y, int cx, int cy, int flags);
        [DllImport("user32.dll", EntryPoint = "GetDC")] private static extern IntPtr HbDC(IntPtr h);
        [DllImport("user32.dll", EntryPoint = "ReleaseDC")] private static extern int HbRelease(IntPtr h, IntPtr dc);
        [DllImport("gdi32.dll", EntryPoint = "BitBlt")] private static extern bool HbBlt(IntPtr to, int x, int y, int w, int h, IntPtr from, int fx, int fy, int rop);
        [DllImport("user32.dll", EntryPoint = "SendMessageW")] private static extern IntPtr HbSend(IntPtr h, int message, IntPtr w, IntPtr l);
        [DllImport("user32.dll", EntryPoint = "IsWindowVisible")] private static extern bool HbVisible(IntPtr h);

        private static void HbPump(int ms, Func<bool> until, Action each)
        {
            var all = System.Diagnostics.Stopwatch.StartNew();
            while (all.ElapsedMilliseconds < ms)
            {
                Application.DoEvents();
                if (each != null) each();
                if (until != null && until()) return;
                Thread.Sleep(4);
            }
        }

        private static void HbLists(Control parent, List<SoftList> into)
        {
            foreach (Control child in parent.Controls)
            {
                var list = child as SoftList;
                if (list != null) into.Add(list);
                HbLists(child, into);
            }
        }

        private static bool HbComposited(IntPtr window)
        {
            for (IntPtr up = HbParent(window); up != IntPtr.Zero; up = HbParent(up))
                if ((HbGetLong(up, -20).ToInt64() & 0x02000000) != 0) return true;
            return false;
        }

        private static string HbName(SettingsForm form, SoftList list)
        {
            return list == form.historyList ? "history" : list == form.pendingList ? "pending" : "other";
        }

        // What a window is to the probe: a list, a list's header, or another.
        private static string HbKind(SettingsForm form, IntPtr window)
        {
            var list = Control.FromHandle(window) as SoftList;
            if (list != null) return "list:" + HbName(form, list);
            IntPtr parent = HbParent(window);
            var owner = parent == IntPtr.Zero ? null : Control.FromHandle(parent) as SoftList;
            if (owner != null && HbSend(parent, 0x101F, IntPtr.Zero, IntPtr.Zero) == window) return "header:" + HbName(form, owner);
            return "other";
        }

        // Each shown list's header band (its header's place inside its clip) and body (its clip's first rows under the
        // header), in the window's coordinates.
        private static void HbPlaces(SettingsForm form, Dictionary<string, Rectangle> bands, Dictionary<string, Rectangle> bodies)
        {
            var lists = new List<SoftList>();
            HbLists(form, lists);
            foreach (SoftList list in lists)
            {
                if (!list.IsHandleCreated || !HbVisible(list.Handle) || list.Parent == null) continue;
                Rectangle header = list.HeaderBounds;
                if (header.IsEmpty) continue;
                Rectangle clip = form.RectangleToClient(list.Parent.RectangleToScreen(list.Parent.ClientRectangle));
                Rectangle band = form.RectangleToClient(list.RectangleToScreen(header));
                band.Intersect(clip);
                if (band.Width <= 0 || band.Height <= 0) continue;
                string name = HbName(form, list);
                bands[name] = band;
                // The rows' top: where a pass that threw the list's paint away left them black (seat sk1b).
                var body = Rectangle.FromLTRB(clip.Left, band.Bottom, clip.Right, Math.Min(clip.Bottom, band.Bottom + band.Height * 2));
                if (body.Width > 0 && body.Height > 0) bodies[name] = body;
            }
        }

        // The window's own surface in `box` (its window DC read back; no screen).
        private static int[] HbPixels(SettingsForm form, Rectangle box)
        {
            var pixels = new int[box.Width * box.Height];
            using (var shot = new Bitmap(box.Width, box.Height, System.Drawing.Imaging.PixelFormat.Format32bppRgb))
            {
                using (Graphics g = Graphics.FromImage(shot))
                {
                    IntPtr into = g.GetHdc();
                    IntPtr from = HbDC(form.Handle);
                    try { HbBlt(into, 0, 0, box.Width, box.Height, from, box.Left, box.Top, 0x00CC0020); }
                    finally { HbRelease(form.Handle, from); g.ReleaseHdc(into); }
                }
                var data = shot.LockBits(new Rectangle(Point.Empty, box.Size), System.Drawing.Imaging.ImageLockMode.ReadOnly,
                                         System.Drawing.Imaging.PixelFormat.Format32bppRgb);
                try
                {
                    for (int y = 0; y < box.Height; y++)
                        Marshal.Copy(new IntPtr(data.Scan0.ToInt64() + (long)y * data.Stride), pixels, y * box.Width, box.Width);
                }
                finally { shot.UnlockBits(data); }
            }
            return pixels;
        }

        // The share of `box` that is pure black on the window's own surface now.
        private static double HbBlack(SettingsForm form, Rectangle box)
        {
            int[] pixels = HbPixels(form, box);
            int black = 0;
            foreach (int p in pixels)
                if (((p >> 16) & 0xFF) <= 8 && ((p >> 8) & 0xFF) <= 8 && (p & 0xFF) <= 8) black++;
            return pixels.Length == 0 ? -1.0 : (double)black / pixels.Length;
        }

        // The share of `box` that stands apart from its commonest colour (a heading's words, the hairline under it).
        private static double HbInk(SettingsForm form, Rectangle box)
        {
            int[] pixels = HbPixels(form, box);
            var counts = new Dictionary<int, int>();
            int common = 0, most = -1;
            foreach (int p in pixels)
            {
                int c = p & 0xFFFFFF, n;
                counts.TryGetValue(c, out n);
                counts[c] = ++n;
                if (n > most) { most = n; common = c; }
            }
            int apart = 0;
            foreach (int p in pixels)
            {
                int c = p & 0xFFFFFF;
                int d = Math.Abs(((c >> 16) & 0xFF) - ((common >> 16) & 0xFF)) + Math.Abs(((c >> 8) & 0xFF) - ((common >> 8) & 0xFF)) +
                        Math.Abs((c & 0xFF) - (common & 0xFF));
                if (d > 60) apart++;
            }
            return pixels.Length == 0 ? -1.0 : (double)apart / pixels.Length;
        }

        private static Dictionary<string, object> HbRead(SettingsForm form)
        {
            var bands = new Dictionary<string, Rectangle>();
            var bodies = new Dictionary<string, Rectangle>();
            HbPlaces(form, bands, bodies);
            var heads = new Dictionary<string, object>();
            var rows = new Dictionary<string, object>();
            foreach (var pair in bands) heads[pair.Key] = HbBlack(form, pair.Value);
            foreach (var pair in bodies) rows[pair.Key] = HbBlack(form, pair.Value);
            var read = new Dictionary<string, object>();
            read["heads"] = heads;
            read["bodies"] = rows;
            return read;
        }

        private static void HbTheme(object value, string theme)
        {
            var map = value as Dictionary<string, object>;
            if (map != null)
            {
                foreach (string key in new List<string>(map.Keys))
                {
                    if (key == "theme" && map[key] is string) map[key] = theme;
                    else HbTheme(map[key], theme);
                }
                return;
            }
            var list = value as List<object>;
            if (list != null) foreach (object one in list) HbTheme(one, theme);
        }

        // History's rows made `count` long from the pinned ones, each a record of its own.
        private static void HbRows(Dictionary<string, object> reply, int count)
        {
            var rows = reply == null ? null : Items(reply, "history");
            if (rows == null || rows.Count == 0) return;
            var made = new List<object>();
            for (int i = 0; i < count; i++)
            {
                var row = new Dictionary<string, object>((Dictionary<string, object>)rows[i % rows.Count]);
                row["interruption_id"] = Str(row, "interruption_id") + "-" + i.ToString(System.Globalization.CultureInfo.InvariantCulture);
                made.Add(row);
            }
            reply["history"] = made;
        }

        internal static int HeaderBandRun(string answersPath, string outPath, string theme, string home)
        {
            Theme.Opened = theme;
            Design.Opened = "soft";
            Palette.AdoptDesign("soft");
            Palette.Adopt(Theme.Current(theme));
            var job = Json.Parse(File.ReadAllText(answersPath, new UTF8Encoding(false))) as Dictionary<string, object>;
            renderAnswers = Items(job, "answers");
            foreach (object item in renderAnswers) HbTheme(item, theme);
            UiFaults.Follow(home, null);
            // The first snapshot held back until the rows are let in: the Dashboard loading, each list's skeleton on screen.
            var snapshotGo = new ManualResetEvent(false);
            int rowsNow = 60;
            PersistentBridge.Answers = delegate(string command, string argument)
            {
                if (command != "dashboard") return RenderAnswer(command, argument);
                snapshotGo.WaitOne(300000);   // let in by the probe; the run's own limit is 420 s
                var reply = RenderAnswer(command, argument);
                HbRows(reply, Volatile.Read(ref rowsNow));
                return reply;
            };
            DialogAnswers = delegate { return false; };
            string nowhere = Path.Combine(Path.GetTempPath(), "car-header-band-nowhere");
            var form = new SettingsForm(new PersistentBridge(nowhere, new Bridge(nowhere)), RenderAnswer("strings", null), null);
            form.StartPosition = FormStartPosition.Manual;
            form.Location = new Point(-30000, -30000);
            form.placedBounds = Rectangle.Empty;
            var said = new Dictionary<string, object>();
            IntPtr h = form.Handle;
            HbSetLong(h, -20, (IntPtr)(HbGetLong(h, -20).ToInt64() | 0x80 | 0x08000000));       // tool window, no activate
            int cloak = 1;
            bool cloaked = HbCloak(h, 13, ref cloak, 4) == 0;                                     // DWMWA_CLOAK
            form.OnLoad(EventArgs.Empty);
            HbShow(h, 4);
            form.OnShown(EventArgs.Empty);
            form.placedBounds = Rectangle.Empty;
            HbPump(20000, delegate { return form.settingsRead; }, null);
            if (cloaked)
            {
                Point at = Screen.PrimaryScreen.WorkingArea.Location;
                HbPlace(h, IntPtr.Zero, at.X, at.Y, 0, 0, 0x0001 | 0x0004 | 0x0010);
            }
            HbPump(600, null, null);
            said["cloaked"] = cloaked;
            said["theme"] = Palette.Theme;
            said["mirrored"] = Mirror.Of(form);

            var steps = new List<object>();
            Dictionary<string, object> step = null;
            var stack = new List<string>();
            bool inPass = false;
            HbProc before = delegate(int code, IntPtr w, IntPtr l)
            {
                try
                {
                    if (code >= 0 && step != null)
                    {
                        var sent = (HbSent)Marshal.PtrToStructure(l, typeof(HbSent));
                        if (sent.Message == 0x000F)
                        {
                            string kind = HbKind(form, sent.Window);
                            if (kind != "other")
                            {
                                string inside = stack.Count == 0 ? "" : stack[stack.Count - 1];
                                ((List<object>)step["seq"]).Add("paint " + kind + (HbComposited(sent.Window) ? " C" : "") +
                                                                (inPass ? " P" : "") + (inside != "" ? " in " + inside : ""));
                            }
                            stack.Add(kind);
                        }
                    }
                }
                catch (Exception e) { said["hook_error"] = e.ToString(); }
                return HbNext(IntPtr.Zero, code, w, l);
            };
            HbProc after = delegate(int code, IntPtr w, IntPtr l)
            {
                try
                {
                    if (code >= 0 && step != null)
                    {
                        var sent = (HbSentRet)Marshal.PtrToStructure(l, typeof(HbSentRet));
                        if (sent.Message == 0x000F && stack.Count > 0) stack.RemoveAt(stack.Count - 1);
                        if (sent.Message == 0x007D && sent.Window == form.pageHost.Handle && sent.WParam.ToInt64() == -20)
                        {
                            bool on = (HbGetLong(sent.Window, -20).ToInt64() & 0x02000000) != 0;
                            ((List<object>)step["seq"]).Add(on ? "PASS BEGINS" : "PASS ENDS");
                            inPass = on;
                            if (!on && step.ContainsKey("press")) ((List<object>)step["pass_end"]).Add(HbRead(form));
                        }
                    }
                }
                catch (Exception e) { said["hook_error"] = e.ToString(); }
                return HbNext(IntPtr.Zero, code, w, l);
            };
            IntPtr hooked = HbHook(4, before, IntPtr.Zero, HbThread());                         // WH_CALLWNDPROC
            IntPtr hookedAfter = HbHook(12, after, IntPtr.Zero, HbThread());                    // WH_CALLWNDPROCRET
            said["hooked"] = hooked != IntPtr.Zero && hookedAfter != IntPtr.Zero;
            Func<string, Dictionary<string, object>> begin = delegate(string name)
            {
                var one = new Dictionary<string, object>();
                one["step"] = name;
                one["seq"] = new List<object>();
                one["pass_end"] = new List<object>();
                one["reads"] = new List<object>();
                one["heads_max"] = new Dictionary<string, object>();
                one["bodies_max"] = new Dictionary<string, object>();
                return one;
            };
            Action<string, Dictionary<string, object>> most = delegate(string key, Dictionary<string, object> taken)
            {
                var max = (Dictionary<string, object>)step[key + "_max"];
                foreach (var pair in (Dictionary<string, object>)taken[key])
                {
                    object was;
                    if (!max.TryGetValue(pair.Key, out was) || (double)was < (double)pair.Value) max[pair.Key] = pair.Value;
                }
            };
            Action read = delegate
            {
                if (step == null) return;
                var now = HbRead(form);
                most("heads", now);
                most("bodies", now);
                var reads = (List<object>)step["reads"];
                if (reads.Count < 200) reads.Add(now);
            };
            Action<Dictionary<string, object>> end = delegate(Dictionary<string, object> one)
            {
                one["snapshot"] = form.snapshot != null;
                var bands = new Dictionary<string, Rectangle>();
                HbPlaces(form, bands, new Dictionary<string, Rectangle>());
                var ink = new Dictionary<string, object>();
                foreach (var pair in bands) ink[pair.Key] = HbInk(form, pair.Value);
                one["ink"] = ink;
                steps.Add(one);
            };
            Action<string, string, int> press = delegate(string name, string page, int pump)
            {
                step = begin(name);
                step["press"] = page;
                step["loading"] = form.snapshot == null;
                step["built_before"] = form.pages.ContainsKey(page);
                try { form.navButtons[page].PerformClick(); }
                catch (Exception e) { step["click_error"] = e.ToString(); }
                step["shown"] = form.currentPage;
                read();
                HbPump(pump, null, read);
                var one = step;
                step = null;
                end(one);
            };
            Func<bool> settled = delegate { return form.snapshot != null && form.bridge.InFlight == 0 && !form.refreshing; };
            Action<string, Action, int> meanwhile = delegate(string name, Action act, int pump)
            {
                step = begin(name);
                act();
                HbPump(20000, settled, read);
                HbPump(pump, null, read);
                var one = step;
                step = null;
                end(one);
            };
            try
            {
                // While the Dashboard loads: History, Pending and History again, each list's skeleton on screen.
                press("loading: history", "history", 500);
                press("loading: pending", "pending", 500);
                press("loading: pending -> history", "history", 500);
                // The rows let in while History shows its skeleton (60 rows: a scroll bar).
                meanwhile("the rows arrive on history", delegate { snapshotGo.Set(); }, 600);
                // After the load.
                press("loaded: pending", "pending", 400);
                press("loaded: pending -> history", "history", 400);
                press("loaded: history -> pending", "pending", 400);
                // History's rows changed while out of sight (3: its scroll bar gone), written in the switch.
                meanwhile("3 rows, history out of sight", delegate { Volatile.Write(ref rowsNow, 3); form.RefreshNow(); }, 100);
                press("loaded: pending -> history, its rows changed", "history", 400);
                // The rows changed again while History shows (60: its scroll bar back, its columns fitted again).
                meanwhile("60 rows, history shown", delegate { Volatile.Write(ref rowsNow, 60); form.RefreshNow(); }, 400);
                // Every other page made ready ahead (the idle turns' steps), then the switches again.
                step = begin("prepare the rest");
                int turns = 0;
                while (turns++ < 3000 && form.PrepareNext()) HbPump(2, null, null);
                step = null;
                press("prepared: history -> pending", "pending", 400);
                press("prepared: pending -> history", "history", 400);
            }
            finally { HbUnhook(hooked); HbUnhook(hookedAfter); snapshotGo.Set(); }
            GC.KeepAlive(before);
            GC.KeepAlive(after);
            said["steps"] = steps;
            // Read by name, so the probe builds against the window without them too (the fix reverted): 0 there.
            var counts = new Dictionary<string, object>();
            var flags = System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Public;
            foreach (var pair in new Dictionary<string, ListView> { { "history", form.historyList }, { "pending", form.pendingList } })
            {
                var list = pair.Value as SoftList;
                if (list == null) continue;
                var one = new Dictionary<string, object>();
                foreach (string name in new[] { "HeaderPainted", "HeaderDeferred" })
                {
                    var property = typeof(SoftList).GetProperty(name, flags);
                    one[name] = property == null ? 0.0 : (double)(int)property.GetValue(list, null);
                }
                one["OwnPaints"] = (double)list.OwnPaints;
                counts[pair.Key] = one;
            }
            said["counts"] = counts;
            form.Close();
            form.Dispose();
            File.WriteAllText(outPath, Json.Write(said), new UTF8Encoding(false));
            return 0;
        }
    }
}
"""


CASES = (("en", "light", False), ("en", "dark", True), ("ar", "light", True))
_BUILT = {}


def _probe_built():
    if not _BUILT:
        import advanced_shots
        folder = tempfile.TemporaryDirectory(prefix="car-header-band-")
        work = Path(folder.name)
        answers = {}
        for locale in ("en", "ar"):
            read, _envelope = advanced_shots.read_answers("standard", "base", locale)
            answers[locale] = work / ("answers-%s.json" % locale)
            answers[locale].write_text(json.dumps(advanced_shots.form_answers(read), ensure_ascii=False), encoding="utf-8")
        probe = work / "HeaderBandProbe.cs"
        probe.write_text(PROBE, encoding="utf-8")
        exe = work / "HeaderBand.exe"
        built = subprocess.run([str(CSC), "/nologo", "/target:winexe", "/platform:x64", "/out:" + str(exe),
                                "/main:CodexAutoResume.HeaderBandProbe", "/win32manifest:" + str(ROOT / "src" / "gui" / "app.manifest"),
                                "/reference:System.dll", "/reference:System.Drawing.dll", "/reference:System.Windows.Forms.dll",
                                *[str(path) for path in guiscan.sources()], str(probe)],
                               capture_output=True, timeout=600, creationflags=NO_WINDOW)
        _BUILT.update(failure=None if built.returncode == 0 else built.stdout.decode("mbcs", "replace")[-3000:],
                      folder=folder, exe=exe, answers=answers)
    return _BUILT


def _probe_run(locale, theme, traced):
    """One run of the probe: (failure, answer, what the run added to its scratch installation's errors.log)."""
    built = _probe_built()
    if built["failure"] is not None:
        return built["failure"], {}, ""
    work = Path(built["folder"].name)
    name = "%s-%s" % (locale, theme)
    out = work / ("out-%s.json" % name)
    home = work / ("home-%s" % name)
    (home / "logs").mkdir(parents=True, exist_ok=True)
    environment = dict(os.environ, CODEX_HOME=str(work / "no-codex"), LOCALAPPDATA=str(work / "no-local"))
    environment.pop(TRACE, None)
    if traced:
        environment[TRACE] = "1"
    done = subprocess.run([str(built["exe"]), str(built["answers"][locale]), str(out), theme, str(home)],
                          capture_output=True, timeout=420, creationflags=NO_WINDOW, env=environment)
    answer = json.loads(out.read_text(encoding="utf-8")) if out.is_file() else {}
    log = home / "logs" / "errors.log"
    written = log.read_text(encoding="utf-8", errors="replace") if log.is_file() else ""
    if done.returncode != 0 or "error" in answer or not answer:
        return "the probe failed (exit %d): %s" % (done.returncode, answer.get("error")), answer, written
    return None, answer, written


def tearDownModule():
    if _BUILT:
        _BUILT["folder"].cleanup()
        _BUILT.clear()


LINE = re.compile(r"(?m)^\d\d:\d\d:\d\d\.\d{3} page (history|pending) (header|list) 0x[0-9A-F]+ (composited|ordinary) "
                  r"rect -?\d+,-?\d+,-?\d+,-?\d+ (painted|skipped): .+$")


@unittest.skipUnless(os.name == "nt" and CSC.is_file(), "needs Windows and the in-box C# compiler")
class HeaderBandTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.runs = {case: _probe_run(*case) for case in CASES}

    def _answer(self, case):
        failure, answer, _written = self.runs[case]
        if failure:
            self.fail(failure)
        self.assertTrue(answer["hooked"])
        self.assertIsNone(answer.get("hook_error"))
        self.assertEqual(answer["theme"], case[1])
        self.assertEqual(answer["mirrored"], case[0] == "ar")
        return answer

    def _switches(self, case):
        """Each press's step that shows History or Pending, checked to be the press it says it is."""
        answer = self._answer(case)
        switches = [step for step in answer["steps"] if step.get("press") in ("history", "pending")]
        self.assertEqual(len(switches), 9)
        for step in switches:
            self.assertEqual(step["shown"], step["press"], step["step"])
            self.assertIsNone(step.get("click_error"))
            self.assertEqual(step["loading"], step["step"].startswith("loading"), step["step"])
        self.assertEqual([step["built_before"] for step in switches[:3]], [False, False, True])
        return switches

    def test_the_header_band_is_never_black_at_the_end_of_a_switchs_pass(self):
        for case in CASES:
            with self.subTest(case=case):
                for step in self._switches(case):
                    self.assertEqual(len(step["pass_end"]), 1, "%s: one composited pass" % step["step"])
                    heads = step["pass_end"][0]["heads"]
                    self.assertIn(step["press"], heads, "%s: its header band read at the pass's end" % step["step"])
                    self.assertLess(heads[step["press"]], 0.05, "%s %s: %.0f%% of the header band black at the end of "
                                    "the pass" % (case, step["step"], 100 * heads[step["press"]]))

    def test_the_header_band_is_never_black_on_any_turn_after(self):
        for case in CASES:
            with self.subTest(case=case):
                for step in self._answer(case)["steps"]:
                    for name, black in step["heads_max"].items():
                        self.assertLess(black, 0.05, "%s %s: %s's header band %.0f%% black" % (case, step["step"], name,
                                                                                               100 * black))

    def test_the_rows_are_never_black(self):
        for case in CASES:
            with self.subTest(case=case):
                for step in self._answer(case)["steps"]:
                    for name, black in step["bodies_max"].items():
                        self.assertLess(black, 0.05, "%s %s: %s's rows %.0f%% black" % (case, step["step"], name, 100 * black))
                    for read in step["pass_end"]:
                        for name, black in read["bodies"].items():
                            self.assertLess(black, 0.05, "%s %s: %s's rows black at the pass's end" % (case, step["step"], name))

    def test_the_header_shows_its_headings_once_settled(self):
        for case in CASES:
            with self.subTest(case=case):
                for step in self._switches(case):
                    ink = step["ink"].get(step["press"], -1.0)
                    self.assertGreater(ink, 0.003, "%s %s: the header band holds no heading (%r)" % (case, step["step"], ink))

    def test_the_pass_paints_the_list_and_no_header_inside_it(self):
        """The list's own paint inside the pass draws the header's place, and no paint of the header is nested in it (a
        nested paint throws a composited pass away, seat sk1b). After the pass an ordinary paint of the list may paint its
        header inside it, as it always has."""
        for case in CASES:
            with self.subTest(case=case):
                for step in self._switches(case):
                    seq = step["seq"]
                    page = step["press"]
                    within = seq[seq.index("PASS BEGINS"):seq.index("PASS ENDS")]
                    self.assertIn("paint list:%s C P" % page, within, "%s %s: %r" % (case, step["step"], within))
                    self.assertFalse([one for one in within if one.startswith("paint header:") and " in list:" in one],
                                     "%s %s: a header painted inside its list's paint: %r" % (case, step["step"], within))

    def test_the_header_paints_itself_after_each_of_the_lists_own_paints(self):
        """Every paint of the header answered by the list (HeaderPaint), one after each of the list's own paints at least
        (OweHeader; the last few may be read before the header's turn)."""
        for case in CASES:
            with self.subTest(case=case):
                counts = self._answer(case)["counts"]
                for name in ("history", "pending"):
                    one = counts[name]
                    self.assertGreater(one["OwnPaints"], 0, "%s %s: %r" % (case, name, one))
                    self.assertGreaterEqual(one["HeaderPainted"], one["OwnPaints"] - 3, "%s %s: %r" % (case, name, one))

    def test_the_trace_writes_each_header_paint_to_errors_log_only_when_asked(self):
        for case in CASES:
            with self.subTest(case=case):
                self._answer(case)
                written = self.runs[case][2]
                lines = LINE.findall(written)
                if not case[2]:
                    self.assertNotIn(TRACE, written, "nothing written with %s unset" % TRACE)
                    self.assertEqual(lines, [])
                    continue
                self.assertIn("] the window: the column headers' paints (%s)" % TRACE, written)
                said = set((page, window, kind, what) for page, window, kind, what in lines)
                for page in ("history", "pending"):
                    self.assertIn((page, "list", "composited", "painted"), said, "%s %s: %r" % (case, page, sorted(said)))
                    self.assertIn((page, "header", "ordinary", "painted"), said, "%s %s: %r" % (case, page, sorted(said)))


class SourceTests(unittest.TestCase):
    def test_the_lists_own_paint_draws_its_headers_place_with_its_children_unclipped_until_it_ends(self):
        own = guiscan.member_body("SoftList", "PaintOwn")
        self.assertLess(own.index("ownPaintDepth++;"), own.index("BeginPaintWithChildren(paint, headerBox, out restore)"))
        self.assertLess(own.index("buffer.Render(screen);"), own.index("finally { EndPaintWithChildren(paint, restore); }"))
        self.assertLess(own.index("finally { EndPaintWithChildren(paint, restore); }"), own.index("ownPaintDepth--;"))
        self.assertLess(own.index("ownPaintDepth--;"), own.index("OweHeader();"))
        begin = guiscan.member_body("SoftList", "BeginPaintWithChildren")
        self.assertLess(begin.index("style & ~WS_CLIPCHILDREN"), begin.index("return BeginPaint(Handle, paint);"))
        self.assertNotIn("new IntPtr(style))", begin, "the style put back only once the paint has ended")
        end = guiscan.member_body("SoftList", "EndPaintWithChildren")
        self.assertLess(end.index("EndPaint(Handle, paint)"), end.index("SetWindowLongPtr(Handle, -16, new IntPtr(restore))"))

    def test_a_header_made_to_wait_no_more_by_the_lists_paint_is_made_to_wait_again_after_it(self):
        own = guiscan.member_body("SoftList", "PaintOwn")
        self.assertLess(own.index("ValidateRect(header, IntPtr.Zero);"), own.index("owedHeader = true;"))
        owe = guiscan.member_body("SoftList", "OweHeader")
        self.assertIn("if (!owedHeader || ownPaintDepth > 0) return;", owe)
        self.assertIn("InvalidateRect(header, IntPtr.Zero, false);", owe)
        body = guiscan.type_body("HeaderPaint")
        proc = body[body.index("protected override void WndProc"):body.index("private void Paint()")]
        refused = proc[proc.index("if (list.ownPaintDepth > 0)"):proc.index("Paint();")]
        self.assertLess(refused.index("ValidateRect(Handle, IntPtr.Zero);"), refused.index("list.owedHeader = true;"))
        self.assertNotIn("BeginPaint", refused)

    def test_the_header_paints_its_ground_then_its_columns(self):
        body = guiscan.type_body("HeaderPaint")
        paint = body[body.index("private void Paint()"):]
        self.assertLess(paint.index("BeginPaint(Handle, paint)"), paint.index("g.FillRectangle(Soft.Fill(list.BackColor)"))
        self.assertLess(paint.index("g.FillRectangle(Soft.Fill(list.BackColor)"),
                        paint.index("SendHeaderMessage(Handle, WM_PRINTCLIENT, into, (IntPtr)PRF_CLIENT)"))
        self.assertLess(paint.index("SendHeaderMessage(Handle, WM_PRINTCLIENT, into, (IntPtr)PRF_CLIENT)"),
                        paint.index("buffer.Render(screen);"))
        self.assertLess(paint.index("buffer.Render(screen);"), paint.index("EndPaint(Handle, paint)"))
        created = guiscan.member_body("SoftList", "OnHandleCreated")
        self.assertLess(created.index("headerPaint = HeaderPaint.Attach(this);"),
                        created.index("pinnedHeader = PinnedHeader.Attach(this);"))

    def test_the_trace_is_off_unless_its_variable_is_set_and_every_line_waits_on_it(self):
        trace = guiscan.type_body("HeaderTrace")
        self.assertIn('string.IsNullOrEmpty(Environment.GetEnvironmentVariable("%s")) ? null : new StringBuilder();' % TRACE,
                      trace)
        self.assertIn("if (kept == null) return;", trace)
        source = guiscan.read("src/gui/SoftList.cs")
        calls = [match.start() for match in re.finditer(r"HeaderTrace\.Line\(", source)]
        self.assertGreaterEqual(len(calls), 3)
        for at in calls:
            self.assertIn("HeaderTrace.On", source[max(0, at - 400):at], source[at - 200:at + 80])
        self.assertIn('if (write != null) write("the column headers\' paints (%s)", text);' % TRACE, trace)
        # Written through the settings window, which hands the trace its page names and errors.log; the controls (SoftList
        # among them) are built into the setup program's window without it (scripts/build/make_setup.py GROUPS).
        self.assertIn("SoftList.TraceThrough(SettingsForm.PageOfAny, Trace);", guiscan.member_body("UiFaults", "Follow"))
        code = "\n".join(line for line in source.splitlines() if not line.strip().startswith("//"))
        self.assertNotIn("UiFaults", code)
        self.assertNotIn(".PageOf", code.replace("HeaderTrace.PageOf", ""))


if __name__ == "__main__":
    unittest.main()
