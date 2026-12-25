r"""A list's column header is drawn by the paint that takes its own paint away, so its place is never left black (v0.6.27 final).

The v0.6.27-beta.6 live check (V8b SK1, SK3): on a switch to History (light, Arabic) or Pending (dark) made while the
Dashboard was still loading - a fresh open, or the reload a looks change makes - the list's column-header band was black
for one frame, full width over the skeleton's rows; never after the load. And (SK4) an empty soft bar along the list's
bottom for a frame.

That black frame was not reproduced here: a cloaked window read back from its own surface at every message boundary of
such switches (about 27,700 reads, the first snapshot held) never showed it. What is pinned instead is the invariant
whose break leaves exactly that shape. While the Dashboard loads, a list answers its paints itself (SoftList.PaintOwn,
its skeleton on screen) and takes its header's own paint away (it draws the header into its own buffer), and the
skeleton's sweep asks it to paint only what lies under the header (SkeletonWait, SkeletonArea), every frame. A header
waiting for its paint then - made in the switch to its page, laid out again as the list takes its size - had its paint
taken away by a paint that did not cover its place: the place kept whatever the window's surface held, and inside a
composited pass (SettingsForm.PaintAtOnce) that is black. Now the list's own paint always asks for its header's place
(BeginPaintWithChildren). The probe: the real window, cloaked, the first snapshot held back throughout; History and then
Pending pressed, each built in the press; the header's place marked on the window's surface and the header made to wait,
then the list asked for what lies under its header - an ordinary paint and the same in a composited pass of the page host
- and the header's place read back: drawn, never marked or black. Light, dark and Arabic (mirrored).

SK4: the list's host placed its soft bars from the list's own bars as read before the list took its size; given its size
the list fits its columns and its bar across the bottom goes. The host reads them again once the list has its size
(SoftListHost.OnLayout); the press's pass ends with no soft bar along the bottom of columns that fit.

GUI test module (it shows a window, cloaked): run on its own, through gui_lock.sh.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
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
    internal static class HeaderPlaceProbe
    {
        [STAThread]
        internal static int Main(string[] argv)
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.SetUnhandledExceptionMode(UnhandledExceptionMode.ThrowException);
            try { return SettingsForm.HeaderInvariantRun(argv[0], argv[1], argv[2]); }
            catch (Exception e) { File.WriteAllText(argv[1], "{\"error\":" + Json.Write(e.ToString()) + "}"); return 3; }
        }
    }

    internal sealed partial class SettingsForm
    {
        [DllImport("user32.dll", EntryPoint = "ShowWindow")] private static extern bool HlShow(IntPtr h, int command);
        [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")] private static extern IntPtr HlGetLong(IntPtr h, int index);
        [DllImport("user32.dll", EntryPoint = "SetWindowLongPtrW")] private static extern IntPtr HlSetLong(IntPtr h, int index, IntPtr value);
        private delegate IntPtr HlProc(int code, IntPtr w, IntPtr l);
        [DllImport("user32.dll", EntryPoint = "SetWindowsHookExW")] private static extern IntPtr HlHook(int id, HlProc proc, IntPtr module, uint thread);
        [DllImport("user32.dll", EntryPoint = "UnhookWindowsHookEx")] private static extern bool HlUnhook(IntPtr hook);
        [DllImport("user32.dll", EntryPoint = "CallNextHookEx")] private static extern IntPtr HlNext(IntPtr hook, int code, IntPtr w, IntPtr l);
        [DllImport("kernel32.dll", EntryPoint = "GetCurrentThreadId")] private static extern uint HlThread();
        [StructLayout(LayoutKind.Sequential)] private struct HlSentRet { public IntPtr Result, LParam, WParam; public uint Message; public IntPtr Window; }
        [DllImport("dwmapi.dll", EntryPoint = "DwmSetWindowAttribute")] private static extern int HlCloak(IntPtr h, int attribute, ref int value, int size);
        [DllImport("user32.dll", EntryPoint = "SetWindowPos")] private static extern bool HlPlace(IntPtr h, IntPtr after, int x, int y, int cx, int cy, int flags);
        [DllImport("user32.dll", EntryPoint = "GetDC")] private static extern IntPtr HlDC(IntPtr h);
        [DllImport("user32.dll", EntryPoint = "ReleaseDC")] private static extern int HlRelease(IntPtr h, IntPtr dc);
        [DllImport("gdi32.dll", EntryPoint = "BitBlt")] private static extern bool HlBlt(IntPtr to, int x, int y, int w, int h, IntPtr from, int fx, int fy, int rop);
        [DllImport("user32.dll", EntryPoint = "SendMessageW")] private static extern IntPtr HlSend(IntPtr h, int message, IntPtr w, IntPtr l);
        [StructLayout(LayoutKind.Sequential)] private struct HlRect { public int Left, Top, Right, Bottom; }
        [DllImport("user32.dll", EntryPoint = "GetUpdateRect")] private static extern bool HlUpdate(IntPtr h, out HlRect rect, bool erase);
        private static void HlPump(int ms, Func<bool> until)
        {
            var all = System.Diagnostics.Stopwatch.StartNew();
            while (all.ElapsedMilliseconds < ms)
            {
                Application.DoEvents();
                if (until != null && until()) return;
                Thread.Sleep(5);
            }
        }

        private static void HlLists(Control parent, List<SoftList> into)
        {
            foreach (Control child in parent.Controls)
            {
                var list = child as SoftList;
                if (list != null) into.Add(list);
                HlLists(child, into);
            }
        }

        private static double HlBlack(System.Drawing.Bitmap shot, Rectangle area)
        {
            area.Intersect(new Rectangle(Point.Empty, shot.Size));
            if (area.Width <= 0 || area.Height <= 0) return -1.0;
            var data = shot.LockBits(area, System.Drawing.Imaging.ImageLockMode.ReadOnly, System.Drawing.Imaging.PixelFormat.Format32bppRgb);
            int black = 0, all = 0;
            try
            {
                var row = new int[area.Width];
                for (int y = 0; y < area.Height; y++)
                {
                    Marshal.Copy(new IntPtr(data.Scan0.ToInt64() + (long)y * data.Stride), row, 0, area.Width);
                    for (int x = 0; x < area.Width; x++)
                    {
                        all++;
                        if ((row[x] & 0xFFFFFF) == 0) black++;
                    }
                }
            }
            finally { shot.UnlockBits(data); }
            return all == 0 ? -1.0 : (double)black / all;
        }

        private static Dictionary<string, object> HlRead(SettingsForm form, string when)
        {
            var read = new Dictionary<string, object>();
            read["when"] = when;
            Size size = form.ClientSize;
            read["size"] = size.Width + "x" + size.Height + (form.IsDisposed ? " disposed" : "") + " " + form.WindowState;
            if (size.Width <= 0 || size.Height <= 0) return read;
            using (var shot = new System.Drawing.Bitmap(size.Width, size.Height, System.Drawing.Imaging.PixelFormat.Format32bppRgb))
            {
                using (Graphics g = Graphics.FromImage(shot))
                {
                    IntPtr into = g.GetHdc();
                    IntPtr from = HlDC(form.Handle);
                    try { HlBlt(into, 0, 0, size.Width, size.Height, from, 0, 0, 0x00CC0020); }
                    finally { HlRelease(form.Handle, from); g.ReleaseHdc(into); }
                }
                Control strip = form.navButtons["overview"].Parent;
                read["tabs"] = HlBlack(shot, form.RectangleToClient(strip.RectangleToScreen(strip.ClientRectangle)));
                var lists = new List<SoftList>();
                HlLists(form, lists);
                var heads = new Dictionary<string, object>();
                var bodies = new Dictionary<string, object>();
                foreach (SoftList list in lists)
                {
                    if (!list.IsHandleCreated || !list.Visible || list.Parent == null) continue;
                    Rectangle clip = form.RectangleToClient(list.Parent.RectangleToScreen(list.Parent.ClientRectangle));
                    Rectangle header = list.HeaderBounds;
                    if (header.IsEmpty) { heads[list.AccessibleName ?? ""] = -2.0; continue; }
                    Rectangle band = form.RectangleToClient(list.RectangleToScreen(header));
                    band.Intersect(clip);
                    heads[list.AccessibleName ?? ""] = HlBlack(shot, band);
                    var host = list.Parent.Parent as SoftListHost;
                    if (host != null) read["across_" + (list.AccessibleName ?? "")] = !host.AcrossBar.Track.IsEmpty;
                    bodies[list.AccessibleName ?? ""] = HlBlack(shot, Rectangle.FromLTRB(clip.Left, band.Bottom, clip.Right, clip.Bottom));
                }
                read["heads"] = heads;
                read["bodies"] = bodies;
            }
            return read;
        }

        private static void HlTheme(object value, string theme)
        {
            var map = value as Dictionary<string, object>;
            if (map != null)
            {
                foreach (string key in new List<string>(map.Keys))
                {
                    if (key == "theme" && map[key] is string) map[key] = theme;
                    else HlTheme(map[key], theme);
                }
                return;
            }
            var list = value as List<object>;
            if (list != null) foreach (object one in list) HlTheme(one, theme);
        }

        // ---- the invariant: a list that answers its paint itself draws its header's place in every paint that takes the
        // header's own paint away - whatever part of the list the paint was asked for, composited or not.
        [DllImport("user32.dll", EntryPoint = "RedrawWindow")] private static extern bool HlRedraw(IntPtr h, IntPtr rect, IntPtr region, int flags);
        [DllImport("user32.dll", EntryPoint = "InvalidateRect")] private static extern bool HlInvalidate(IntPtr h, IntPtr rect, bool erase);
        [DllImport("user32.dll", EntryPoint = "FillRect")] private static extern int HlFill(IntPtr dc, ref HlRect rect, IntPtr brush);
        [DllImport("gdi32.dll", EntryPoint = "CreateSolidBrush")] private static extern IntPtr HlBrush(int colour);
        [DllImport("gdi32.dll", EntryPoint = "DeleteObject")] private static extern bool HlDelete(IntPtr item);
        [DllImport("user32.dll", EntryPoint = "GetClientRect")] private static extern bool HlClient(IntPtr h, out HlRect rect);

        // The share of the header's place on the window's own surface that is the mark (magenta) or pure black.
        private static double HlMarked(SettingsForm form, SoftList list)
        {
            Rectangle header = list.HeaderBounds;
            if (header.IsEmpty) return -1.0;
            Rectangle band = form.RectangleToClient(list.RectangleToScreen(header));
            Rectangle clip = form.RectangleToClient(list.Parent.RectangleToScreen(list.Parent.ClientRectangle));
            band.Intersect(clip);
            if (band.Width <= 0 || band.Height <= 0) return -1.0;
            using (var shot = new System.Drawing.Bitmap(band.Width, band.Height, System.Drawing.Imaging.PixelFormat.Format32bppRgb))
            {
                using (Graphics g = Graphics.FromImage(shot))
                {
                    IntPtr into = g.GetHdc();
                    IntPtr from = HlDC(form.Handle);
                    try { HlBlt(into, 0, 0, band.Width, band.Height, from, band.Left, band.Top, 0x00CC0020); }
                    finally { HlRelease(form.Handle, from); g.ReleaseHdc(into); }
                }
                var data = shot.LockBits(new Rectangle(Point.Empty, band.Size), System.Drawing.Imaging.ImageLockMode.ReadOnly,
                                         System.Drawing.Imaging.PixelFormat.Format32bppRgb);
                int marked = 0, all = 0;
                try
                {
                    var row = new int[band.Width];
                    for (int y = 0; y < band.Height; y++)
                    {
                        Marshal.Copy(new IntPtr(data.Scan0.ToInt64() + (long)y * data.Stride), row, 0, band.Width);
                        for (int x = 0; x < band.Width; x++)
                        {
                            all++;
                            int c = row[x] & 0xFFFFFF;
                            if (c == 0 || c == 0xFF00FF) marked++;
                        }
                    }
                }
                finally { shot.UnlockBits(data); }
                return all == 0 ? -1.0 : (double)marked / all;
            }
        }

        // The header's place marked on the window's surface (its own DC: what it covers, nothing else), and the header made
        // to wait for its paint, as a header just made or just laid out waits.
        private static void HlMarkHeader(SoftList list)
        {
            IntPtr header = HlSend(list.Handle, 0x101F, IntPtr.Zero, IntPtr.Zero);   // LVM_GETHEADER
            HlRect box;
            HlClient(header, out box);
            IntPtr dc = HlDC(header);
            IntPtr brush = HlBrush(0xFF00FF);
            try { HlFill(dc, ref box, brush); }
            finally { HlDelete(brush); HlRelease(header, dc); }
            HlInvalidate(header, IntPtr.Zero, false);
        }

        // How many of the header's paints the list has answered (SoftList.HeaderPainted, v0.6.27 final): read by name, 0
        // where the window has none.
        private static int HlHeaderPainted(SoftList list)
        {
            var property = typeof(SoftList).GetProperty("HeaderPainted", System.Reflection.BindingFlags.Instance |
                System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Public);
            return property == null ? 0 : (int)property.GetValue(list, null);
        }

        private static bool HlHeaderWaits(SoftList list)
        {
            IntPtr header = HlSend(list.Handle, 0x101F, IntPtr.Zero, IntPtr.Zero);
            HlRect waits;
            return HlUpdate(header, out waits, false);
        }

        internal static int HeaderInvariantRun(string answersPath, string outPath, string theme)
        {
            Theme.Opened = theme;
            Design.Opened = "soft";
            Palette.AdoptDesign("soft");
            Palette.Adopt(Theme.Current(theme));
            var job = Json.Parse(File.ReadAllText(answersPath, new UTF8Encoding(false))) as Dictionary<string, object>;
            renderAnswers = Items(job, "answers");
            foreach (object item in renderAnswers) HlTheme(item, theme);
            // The first snapshot held back for the whole run: the Dashboard still loading, its skeleton on screen.
            var snapshotGo = new ManualResetEvent(false);
            PersistentBridge.Answers = delegate(string command, string argument)
            {
                if (command == "dashboard") snapshotGo.WaitOne(60000);
                return RenderAnswer(command, argument);
            };
            DialogAnswers = delegate { return false; };
            string nowhere = Path.Combine(Path.GetTempPath(), "car-header-invariant-nowhere");
            var form = new SettingsForm(new PersistentBridge(nowhere, new Bridge(nowhere)), RenderAnswer("strings", null), null);
            form.StartPosition = FormStartPosition.Manual;
            form.Location = new Point(-30000, -30000);
            form.placedBounds = Rectangle.Empty;
            var said = new Dictionary<string, object>();
            IntPtr h = form.Handle;
            HlSetLong(h, -20, (IntPtr)(HlGetLong(h, -20).ToInt64() | 0x80 | 0x08000000));       // tool window, no activate
            int cloak = 1;
            bool cloaked = HlCloak(h, 13, ref cloak, 4) == 0;                                     // DWMWA_CLOAK
            form.OnLoad(EventArgs.Empty);
            HlShow(h, 4);
            form.OnShown(EventArgs.Empty);
            form.placedBounds = Rectangle.Empty;
            HlPump(20000, delegate { return form.settingsRead; });
            if (cloaked)
            {
                Point at = Screen.PrimaryScreen.WorkingArea.Location;
                HlPlace(h, IntPtr.Zero, at.X, at.Y, 0, 0, 0x0001 | 0x0004 | 0x0010);
            }
            HlPump(600, null);
            said["cloaked"] = cloaked;
            said["theme"] = Palette.Theme;
            said["mirrored"] = Mirror.Of(form);
            said["rest"] = HlRead(form, "at rest");
            var pages = new List<object>();
            // The page switch's pass, its end read as the page host's composited style is taken off (PaintAtOnce).
            Dictionary<string, object> open = null;
            HlProc ended = delegate(int code, IntPtr w, IntPtr l)
            {
                if (code >= 0 && open != null && !open.ContainsKey("pass_across"))
                {
                    var sent = (HlSentRet)Marshal.PtrToStructure(l, typeof(HlSentRet));
                    if (sent.Message == 0x007D && sent.Window == form.pageHost.Handle && sent.WParam.ToInt64() == -20 &&
                        (HlGetLong(sent.Window, -20).ToInt64() & 0x02000000) == 0)
                    {
                        var lists = new List<SoftList>();
                        HlLists(form.pages[(string)open["page"]], lists);
                        var host = lists.Count == 0 ? null : lists[0].Parent.Parent as SoftListHost;
                        open["pass_across"] = host != null && !host.AcrossBar.Track.IsEmpty;
                        open["pass_across_native"] = host != null && host.OverflowingAcross;
                    }
                }
                return HlNext(IntPtr.Zero, code, w, l);
            };
            IntPtr hooked = HlHook(12, ended, IntPtr.Zero, HlThread());                          // WH_CALLWNDPROCRET
            said["hooked"] = hooked != IntPtr.Zero;
            try
            {
                foreach (string name in new[] { "history", "pending" })
                {
                    var one = new Dictionary<string, object>();
                    one["page"] = name;
                    one["snapshot"] = form.snapshot != null;
                    one["built_before"] = form.pages.ContainsKey(name);
                    open = one;
                    try { form.navButtons[name].PerformClick(); }
                    finally { open = null; }
                    one["shown"] = form.currentPage;
                    HlPump(400, null);
                    var lists = new List<SoftList>();
                    HlLists(form.pages[name], lists);
                    SoftList list = lists[0];
                    one["skeleton"] = list.Skeleton != null && list.Skeleton.OnScreen;
                    one["handle"] = list.IsHandleCreated;
                    var hostNow = list.Parent.Parent as SoftListHost;
                    one["settled_across"] = hostNow != null && !hostNow.AcrossBar.Track.IsEmpty;
                    one["settled_across_native"] = hostNow != null && hostNow.OverflowingAcross;
                    Rectangle area = ((ISkeletonFace)list).SkeletonArea;

                    // 1. An ordinary paint asked for what lies under the header (the skeleton's sweep), the header waiting.
                    HlMarkHeader(list);
                    one["marked"] = HlMarked(form, list);
                    one["header_waited"] = HlHeaderWaits(list);
                    int own = list.OwnPaints;
                    int headerOwn = HlHeaderPainted(list);
                    list.Invalidate(area);
                    HlRedraw(list.Handle, IntPtr.Zero, IntPtr.Zero, 0x0100);                          // RDW_UPDATENOW
                    one["ordinary_own"] = list.OwnPaints > own;
                    one["ordinary"] = HlMarked(form, list);
                    one["ordinary_header_waits"] = HlHeaderWaits(list);
                    one["ordinary_header_painted"] = HlHeaderPainted(list) > headerOwn;
                    HlPump(50, null);

                    // 2. The same inside a composited pass of the page host (PaintAtOnce's).
                    HlMarkHeader(list);
                    long style = HlGetLong(form.pageHost.Handle, -20).ToInt64();
                    HlSetLong(form.pageHost.Handle, -20, (IntPtr)(style | 0x02000000));
                    own = list.OwnPaints;
                    try
                    {
                        list.Invalidate(area);
                        HlRedraw(h, IntPtr.Zero, IntPtr.Zero, 0x0100 | 0x0080);                        // RDW_UPDATENOW | RDW_ALLCHILDREN
                    }
                    finally { HlSetLong(form.pageHost.Handle, -20, (IntPtr)style); }
                    one["composited_own"] = list.OwnPaints > own;
                    one["composited"] = HlMarked(form, list);
                    HlPump(50, null);
                    pages.Add(one);
                }
            }
            finally { HlUnhook(hooked); snapshotGo.Set(); }
            GC.KeepAlive(ended);
            said["pages"] = pages;
            said["snapshot_after"] = form.snapshot != null;
            form.Close();
            form.Dispose();
            File.WriteAllText(outPath, Json.Write(said), new UTF8Encoding(false));
            return 0;
        }
    }
}
"""


_BUILT = {}


def _probe_built():
    if not _BUILT:
        import advanced_shots
        folder = tempfile.TemporaryDirectory(prefix="car-header-place-")
        work = Path(folder.name)
        answers = {}
        for locale in ("en", "ar"):
            read, _envelope = advanced_shots.read_answers("standard", "base", locale)
            answers[locale] = work / ("answers-%s.json" % locale)
            answers[locale].write_text(json.dumps(advanced_shots.form_answers(read), ensure_ascii=False), encoding="utf-8")
        probe = work / "HeaderPlaceProbe.cs"
        probe.write_text(PROBE, encoding="utf-8")
        exe = work / "HeaderPlace.exe"
        built = subprocess.run([str(CSC), "/nologo", "/target:winexe", "/platform:x64", "/out:" + str(exe),
                                "/main:CodexAutoResume.HeaderPlaceProbe", "/win32manifest:" + str(ROOT / "src" / "gui" / "app.manifest"),
                                "/reference:System.dll", "/reference:System.Drawing.dll", "/reference:System.Windows.Forms.dll",
                                *[str(path) for path in guiscan.sources()], str(probe)],
                               capture_output=True, timeout=600, creationflags=NO_WINDOW)
        _BUILT.update(failure=None if built.returncode == 0 else built.stdout.decode("mbcs", "replace")[-3000:],
                      folder=folder, exe=exe, answers=answers)
    return _BUILT


def _probe_run(locale, theme):
    """One run of the probe in `locale` and `theme`: (failure, answer)."""
    built = _probe_built()
    if built["failure"] is not None:
        return built["failure"], {}
    work = Path(built["folder"].name)
    out = work / ("out-%s-%s.json" % (locale, theme))
    environment = dict(os.environ, CODEX_HOME=str(work / "no-codex"), LOCALAPPDATA=str(work / "no-local"))
    done = subprocess.run([str(built["exe"]), str(built["answers"][locale]), str(out), theme], capture_output=True,
                          timeout=300, creationflags=NO_WINDOW, env=environment)
    answer = json.loads(out.read_text(encoding="utf-8")) if out.is_file() else {}
    if done.returncode != 0 or "error" in answer or not answer:
        return "the probe failed (exit %d): %s" % (done.returncode, answer.get("error")), answer
    return None, answer


def tearDownModule():
    if _BUILT:
        _BUILT["folder"].cleanup()
        _BUILT.clear()


@unittest.skipUnless(os.name == "nt" and CSC.is_file(), "needs Windows and the in-box C# compiler")
class HeaderPlaceTests(unittest.TestCase):
    """The real window, cloaked, its first snapshot held back for the whole run (the Dashboard still loading, the skeleton on
    screen); History and then Pending pressed, each built in the press. On each list, its header's place marked on the
    window's surface and the header made to wait for its paint, then the list asked to paint what lies under the header
    (the skeleton's own request): an ordinary paint, then the same inside a composited pass of the page host (PaintAtOnce's).
    The header's place must be drawn by that paint, never left marked or black. Light, dark and Arabic (mirrored)."""

    CASES = (("en", "light"), ("en", "dark"), ("ar", "light"))

    @classmethod
    def setUpClass(cls):
        cls.runs = {case: _probe_run(case[0], case[1]) for case in cls.CASES}

    def _pages(self, case):
        failure, answer = self.runs[case]
        if failure:
            self.fail(failure)
        self.assertTrue(answer["hooked"])
        self.assertEqual(answer["theme"], case[1])
        self.assertEqual(answer["mirrored"], case[0] == "ar")
        if not 0.0 <= answer["rest"]["tabs"] < 0.5:
            self.skipTest("the window's own surface reads back black or not at all here (%r)" % answer["rest"])
        pages = answer["pages"]
        self.assertEqual([page["shown"] for page in pages], ["history", "pending"])
        for page in pages:
            self.assertFalse(page["snapshot"], "pressed while the Dashboard still loads")
            self.assertFalse(page["built_before"], "%s built in the press" % page["page"])
            self.assertTrue(page["handle"] and page["skeleton"], "%s's list shows its skeleton" % page["page"])
            if not page["marked"] > 0.9:
                self.skipTest("the header's place cannot be marked on the window's surface here (%r)" % page)
        return pages

    def test_an_ordinary_paint_for_the_rows_draws_the_waiting_headers_place(self):
        for case in self.CASES:
            with self.subTest(case=case):
                for page in self._pages(case):
                    self.assertTrue(page["header_waited"])
                    self.assertTrue(page["ordinary_own"], "the list answered the paint itself (its skeleton on screen)")
                    self.assertLess(page["ordinary"], 0.05, "%s %s: %.0f%% of the header's place left as it was" %
                                    (case, page["page"], 100 * page["ordinary"]))
                    self.assertFalse(page["ordinary_header_waits"], "the header still waiting after the list's paint")
                    # v0.6.27 final (seat hdr2): the list's paint draws the header's place and makes the header wait
                    # again once it is over (SoftList.OweHeader), so the header paints itself next - here in the same
                    # update, after the list (SoftList.HeaderPaint).
                    self.assertTrue(page["ordinary_header_painted"], "the header not painted after the list's paint")

    def test_a_composited_pass_for_the_rows_draws_the_waiting_headers_place(self):
        for case in self.CASES:
            with self.subTest(case=case):
                for page in self._pages(case):
                    self.assertTrue(page["composited_own"])
                    self.assertLess(page["composited"], 0.05, "%s %s: %.0f%% of the header's place black or left as it "
                                    "was after the pass" % (case, page["page"], 100 * page["composited"]))

    def test_the_press_pass_shows_no_bar_along_the_bottom_of_columns_that_fit(self):
        for case in self.CASES:
            with self.subTest(case=case):
                for page in self._pages(case):
                    self.assertFalse(page["settled_across_native"], "the columns fit the list once laid out")
                    self.assertIn("pass_across", page, "the end of the press's pass read")
                    self.assertFalse(page["pass_across"], "%s %s: the soft bar along the bottom was placed for the pass"
                                     % (case, page["page"]))


class SourceTests(unittest.TestCase):
    def test_the_lists_own_paint_asks_for_its_headers_place(self):
        own = guiscan.member_body("SoftList", "PaintOwn")
        self.assertIn("BeginPaintWithChildren(paint, headerBox, out restore)", own)
        begin = guiscan.member_body("SoftList", "BeginPaintWithChildren")
        self.assertLess(begin.index("style & ~WS_CLIPCHILDREN"), begin.index("InvalidateRect(Handle, ref place, false);"))
        self.assertLess(begin.index("InvalidateRect(Handle, ref place, false);"), begin.index("BeginPaint(Handle, paint)"))

    def test_the_host_reads_the_lists_bars_again_once_it_has_its_size(self):
        layout = guiscan.member_body("SoftListHost", "OnLayout")
        self.assertLess(layout.index("List.SetBounds(0, 0, rows + beside, tall + below);"),
                        layout.index("if (NativeBar == native && NativeAcross == nativeAcross) break;"))
        self.assertIn("for (int placed = 0; placed < 2; placed++)", layout)


if __name__ == "__main__":
    unittest.main()
