r"""A list shown by a page switch is painted with its rows and ground in the switch's one paint, never black (v0.6.27-beta.2).

The maintainer, 2026-12-07, with a screen recording of the installed advanced v0.6.26 Dashboard: every switch between History
and Pending, both ways and every time, showed the page whole - header, tabs, column headings, the side card, the buttons -
except the list's body, solid black for 1-2 frames (33-60 ms at the recording's 30 fps), then the page as it should be.

The cause (gui/Dashboard.cs PaintAtOnce, gui/SoftList.cs SoftList): since v0.6.24-beta.3 a page shown is painted offscreen
and put on the window's surface in one go - WS_EX_COMPOSITED on the page host for that one paint (RDW_UPDATENOW |
RDW_ALLCHILDREN). Traced message by message in this probe (no pixels): inside that pass each list got its WM_ERASEBKGND and
WM_PAINT, and after the ListView's own WM_PAINT the list waited to be painted AGAIN - with its native buffer
(LVS_EX_DOUBLEBUFFER, which WinForms sets for OptimizedDoubleBuffer) on, and with it turned off for the pass alike - and
the next ordinary paint, the pass's style taken off, painted it. The ListView put nothing of its body into the pass's
buffer, which is black where nothing is painted, and its rows came 1-2 frames later. The column header, a window of its
own, came whole in the pass.

Now a paint that comes while a window around the list is composited is answered by the list itself
(SoftList.PaintsItself, PaintOwn): its ground, then its rows drawn by the ListView into a buffer of the list's own
(WM_PRINTCLIENT, owner-drawn as ever through DrawCell - the way a picture of the window draws a list), and that buffer
put into the pass, beside the header. (The pass leaves every control it painted to be painted once more after it - an
EndPaint inside a composited pass marks the window again, measured for every child alike - and that ordinary paint draws
the same rows; what is seen in between is now the list's rows, not black.)

The live probe: the real window, standard edition, cloaked on a monitor (or 30000 px off the desktop if it cannot be
cloaked), never activated, answered from the pictures' pinned answers; History and Pending pressed in turn, four switches.
A hook before each window procedure reads, at every paint a list gets, whether a window around it is composited, and
around it how many of its cells were drawn and whether it answered the paint itself - messages and counts, no pixels.

v0.6.27-beta.3 (seat sk1): the beta.2 live check (V8b SK1) still saw it once - the first switch to History on the
Dashboard the update had just opened: the column header drawn, the body black, the buttons below drawn. The pass paints
only what waits to be painted; a list that waited for less than its body, or for nothing, while its header (a window of
its own) waited, was left out of the pass, and the pass's buffer is black where nothing is painted. Now PaintAtOnce makes
every list shown wait to be painted whole as the pass begins (ListsWaitWhole). The second probe (ListWholeTests) holds the
first snapshot back, presses History (built in the click, its skeleton waiting), lets the snapshot in, then presses
Pending and History; as each pass begins it leaves every shown list waiting for nothing, and reads that each list is
painted inside the pass, whole (all it shows waiting) and by itself. Without the fix no shown list got a paint in any of
the three passes.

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
for _path in (str(ROOT / "src"), str(ROOT / "build"), str(ROOT / "tests")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

import guiscan  # noqa: E402

CSC = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET" / "Framework64" / "v4.0.30319" / "csc.exe"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


class SourceTests(unittest.TestCase):
    def test_a_paint_inside_a_composited_pass_is_the_lists_own(self):
        # The list's own WndProc, not its PinnedHeader's (a NativeWindow inside it, with a WndProc of its own).
        body = guiscan.type_body("SoftList")
        proc = body[body.index("messageDepth++;"):]
        self.assertIn("if (m.Msg == WM_PAINT && m.WParam == IntPtr.Zero && PaintsItself) PaintOwn(ref m);", proc)
        self.assertIn("else if (m.Msg == WM_ERASEBKGND && PaintsItself) m.Result = (IntPtr)1;", proc)
        # Properties, read from the type's body by their own lines.
        # ... or while its skeleton is on screen (tests/test_gui_skeleton.py).
        self.assertIn("get { return IsHandleCreated && !IsDisposed && !RecreatingHandle && (ComposedAround || SkeletonOnScreen); }", body)
        around = body[body.index("internal bool ComposedAround"):body.index("private bool PaintsItself")]
        self.assertIn("for (Control up = Parent; up != null; up = up.Parent)", around)
        self.assertIn("WS_EX_COMPOSITED", around)

    def test_the_own_paint_is_the_listviews_rows_in_a_buffer_beside_the_header(self):
        own = guiscan.member_body("SoftList", "PaintOwn")
        self.assertLess(own.index("BeginPaint(Handle, paint)"), own.index("ExcludeClipRect(dc, header.Left"))
        self.assertLess(own.index("g.FillRectangle(Soft.Fill(BackColor)"), own.index("WM_PRINTCLIENT, into"))
        self.assertLess(own.index("WM_PRINTCLIENT, into"), own.index("buffer.Render(screen);"))
        self.assertIn("EndPaint(Handle, paint)", own)
        for forbidden in ("PrintWindow", "BitBlt", "CopyFromScreen", "DrawToBitmap"):
            self.assertNotIn(forbidden, own)

    def test_the_page_switch_still_paints_its_page_in_one_composited_pass(self):
        at_once = guiscan.member_body("SettingsForm", "PaintAtOnce")
        self.assertLess(at_once.index("style | WS_EX_COMPOSITED"), at_once.index("try { PaintNow(this); }"))
        # v0.6.27-beta.3 (seat sk1): every list shown waits to be painted whole as the pass begins (ListWholeTests).
        self.assertLess(at_once.index("style | WS_EX_COMPOSITED"), at_once.index("ListsWaitWhole(host);"))
        self.assertLess(at_once.index("ListsWaitWhole(host);"), at_once.index("try { PaintNow(this); }"))
        whole = guiscan.member_body("SettingsForm", "ListsWaitWhole")
        self.assertIn("RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN", whole)
        self.assertIn("Soft.OwnVisible(child)", whole)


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
    internal static class ListPassProbe
    {
        [STAThread]
        internal static int Main(string[] argv)
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.SetUnhandledExceptionMode(UnhandledExceptionMode.ThrowException);
            try { return argv.Length > 2 && argv[2] == "whole" ? SettingsForm.ListWholeRun(argv[0], argv[1])
                                                             : SettingsForm.ListPassRun(argv[0], argv[1]); }
            catch (Exception e) { File.WriteAllText(argv[1], "{\"error\":" + Json.Write(e.ToString()) + "}"); return 3; }
        }
    }

    internal sealed partial class SettingsForm
    {
        [DllImport("user32.dll", EntryPoint = "ShowWindow")] private static extern bool PassShowWindow(IntPtr h, int command);
        [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")] private static extern IntPtr PassGetLong(IntPtr h, int index);
        [DllImport("user32.dll", EntryPoint = "SetWindowLongPtrW")] private static extern IntPtr PassSetLong(IntPtr h, int index, IntPtr value);
        [DllImport("user32.dll", EntryPoint = "GetParent")] private static extern IntPtr PassParent(IntPtr h);
        [DllImport("user32.dll", EntryPoint = "GetUpdateRect")] private static extern bool PassWaits(IntPtr h, IntPtr rect, bool erase);
        private delegate IntPtr PassHookProc(int code, IntPtr w, IntPtr l);
        private delegate IntPtr PassRetProc(int code, IntPtr w, IntPtr l);
        [DllImport("user32.dll", EntryPoint = "SetWindowsHookExW")] private static extern IntPtr PassSetHook(int id, PassRetProc proc, IntPtr module, uint thread);
        [StructLayout(LayoutKind.Sequential)] private struct PassSentRet { public IntPtr Result, LParam, WParam; public uint Message; public IntPtr Window; }
        [DllImport("user32.dll", EntryPoint = "SetWindowsHookExW")] private static extern IntPtr PassSetHook(int id, PassHookProc proc, IntPtr module, uint thread);
        [DllImport("user32.dll", EntryPoint = "UnhookWindowsHookEx")] private static extern bool PassUnhook(IntPtr hook);
        [DllImport("user32.dll", EntryPoint = "CallNextHookEx")] private static extern IntPtr PassNextHook(IntPtr hook, int code, IntPtr w, IntPtr l);
        [DllImport("kernel32.dll", EntryPoint = "GetCurrentThreadId")] private static extern uint PassThreadId();
        [StructLayout(LayoutKind.Sequential)] private struct PassSent { public IntPtr LParam, WParam; public uint Message; public IntPtr Window; }
        [DllImport("dwmapi.dll", EntryPoint = "DwmSetWindowAttribute")] private static extern int PassCloak(IntPtr h, int attribute, ref int value, int size);
        [DllImport("user32.dll", EntryPoint = "SetWindowPos")] private static extern bool PassPlace(IntPtr h, IntPtr after, int x, int y, int cx, int cy, int flags);

        private static void PassPump(int ms, Func<bool> until)
        {
            var all = System.Diagnostics.Stopwatch.StartNew();
            while (all.ElapsedMilliseconds < ms)
            {
                Application.DoEvents();
                if (until != null && until()) return;
                Thread.Sleep(5);
            }
        }

        // Whether a window around `window` (not the window itself) is composited now.
        private static bool PassComposited(IntPtr window)
        {
            for (IntPtr up = PassParent(window); up != IntPtr.Zero; up = PassParent(up))
                if ((PassGetLong(up, -20).ToInt64() & 0x02000000) != 0) return true;
            return false;
        }

        private static void PassLists(Control parent, List<SoftList> into)
        {
            foreach (Control child in parent.Controls)
            {
                var list = child as SoftList;
                if (list != null) into.Add(list);
                PassLists(child, into);
            }
        }

        internal static int ListPassRun(string answersPath, string outPath)
        {
            Theme.Opened = "light";
            Design.Opened = "soft";
            Palette.AdoptDesign("soft");
            Palette.Adopt(Theme.Current("light"));
            var job = Json.Parse(File.ReadAllText(answersPath, new UTF8Encoding(false))) as Dictionary<string, object>;
            renderAnswers = Items(job, "answers");
            PersistentBridge.Answers = delegate(string command, string argument) { return RenderAnswer(command, argument); };
            DialogAnswers = delegate { return false; };
            string nowhere = Path.Combine(Path.GetTempPath(), "car-list-pass-nowhere");
            var form = new SettingsForm(new PersistentBridge(nowhere, new Bridge(nowhere)), RenderAnswer("strings", null), null);
            form.StartPosition = FormStartPosition.Manual;
            form.Location = new Point(-30000, -30000);
            form.placedBounds = Rectangle.Empty;
            IntPtr h = form.Handle;
            PassSetLong(h, -20, (IntPtr)(PassGetLong(h, -20).ToInt64() | 0x80 | 0x08000000));   // tool window, no activate
            int cloak = 1;
            bool cloaked = PassCloak(h, 13, ref cloak, 4) == 0;                                     // DWMWA_CLOAK
            form.OnLoad(EventArgs.Empty);
            PassShowWindow(h, 4);
            form.OnShown(EventArgs.Empty);
            form.placedBounds = Rectangle.Empty;
            PassPump(20000, delegate { return form.snapshot != null && form.settingsRead && form.bridge.InFlight == 0; });
            if (cloaked)
            {
                Point at = Screen.PrimaryScreen.WorkingArea.Location;
                PassPlace(h, IntPtr.Zero, at.X, at.Y, 0, 0, 0x0001 | 0x0004 | 0x0010);
            }
            PassPump(300, null);
            var said = new Dictionary<string, object>();
            said["cloaked"] = cloaked;

            var paints = new List<object>();
            bool pressing = false;
            int cells = 0;
            var listsAll = new List<SoftList>();
            PassLists(form, listsAll);
            var hooked2 = new HashSet<SoftList>();
            Action hookCells = delegate
            {
                listsAll.Clear();
                PassLists(form, listsAll);
                foreach (SoftList one in listsAll)
                    if (hooked2.Add(one)) one.DrawSubItem += delegate { cells++; };
            };
            hookCells();
            Dictionary<string, object> open = null;
            PassHookProc hook = delegate(int code, IntPtr w, IntPtr l)
            {
                if (code >= 0 && pressing)
                {
                    var sent = (PassSent)Marshal.PtrToStructure(l, typeof(PassSent));
                    if (sent.Message == 0x000F)
                    {
                        var list = Control.FromHandle(sent.Window) as SoftList;
                        if (list != null && form.Contains(list))
                        {
                            hookCells();
                            var paint = new Dictionary<string, object>();
                            paint["list"] = list.AccessibleName ?? "";
                            paint["composited"] = PassComposited(sent.Window);
                            paint["rows"] = (double)list.Items.Count;
                            paint["cells_before"] = (double)cells;
                            paint["own_before"] = (double)list.OwnPaints;
                            paints.Add(paint);
                            open = paint;
                        }
                    }
                }
                return PassNextHook(IntPtr.Zero, code, w, l);
            };
            PassRetProc afterPaint = delegate(int code, IntPtr w, IntPtr l)
            {
                if (code >= 0 && pressing && open != null)
                {
                    var sent = (PassSentRet)Marshal.PtrToStructure(l, typeof(PassSentRet));
                    var list = sent.Message == 0x000F ? Control.FromHandle(sent.Window) as SoftList : null;
                    if (list != null && form.Contains(list))
                    {
                        open["cells"] = (double)cells - (double)open["cells_before"];
                        open["answered_itself"] = list.OwnPaints > (double)open["own_before"];
                        open = null;
                    }
                }
                return PassNextHook(IntPtr.Zero, code, w, l);
            };
            IntPtr hooked = PassSetHook(4, hook, IntPtr.Zero, PassThreadId());                     // WH_CALLWNDPROC
            IntPtr hookedAfter = PassSetHook(12, afterPaint, IntPtr.Zero, PassThreadId());              // WH_CALLWNDPROCRET
            said["hooked"] = hooked != IntPtr.Zero;
            var presses = new List<object>();
            try
            {
                foreach (string name in new[] { "history", "pending", "history", "pending" })
                {
                    PassPump(400, delegate { return form.bridge.InFlight == 0 && !form.refreshing; });
                    hookCells();
                    pressing = true;
                    try { form.navButtons[name].PerformClick(); }
                    finally { pressing = false; }
                    var press = new Dictionary<string, object>();
                    press["page"] = name;
                    press["shown"] = form.currentPage;
                    var lists = new List<SoftList>();
                    PassLists(form, lists);
                    var after = new List<object>();
                    foreach (SoftList list in lists)
                    {
                        if (!list.IsHandleCreated || !list.Visible) continue;
                        var one = new Dictionary<string, object>();
                        one["list"] = list.AccessibleName ?? "";
                        one["waits"] = PassWaits(list.Handle, IntPtr.Zero, false);
                        after.Add(one);
                    }
                    press["shown_lists"] = after;
                    presses.Add(press);
                }
            }
            finally { PassUnhook(hooked); PassUnhook(hookedAfter); }
            GC.KeepAlive(hook);
            GC.KeepAlive(afterPaint);
            said["paints"] = paints;
            said["presses"] = presses;
            form.Close();
            form.Dispose();
            File.WriteAllText(outPath, Json.Write(said), new UTF8Encoding(false));
            return 0;
        }

        // ---- v0.6.27-beta.3 (seat sk1): every list shown is painted whole in the pass, whatever wait it held as it began
        [DllImport("user32.dll", EntryPoint = "ValidateRect")] private static extern bool WholeValidate(IntPtr h, IntPtr rect);
        [StructLayout(LayoutKind.Sequential)] private struct WholeRect { public int Left, Top, Right, Bottom; }
        [DllImport("user32.dll", EntryPoint = "GetUpdateRect")] private static extern bool WholeUpdate(IntPtr h, out WholeRect rect, bool erase);
        [DllImport("user32.dll", EntryPoint = "GetClientRect")] private static extern bool WholeClient(IntPtr h, out WholeRect rect);
        [DllImport("user32.dll", EntryPoint = "MapWindowPoints")] private static extern int WholeMap(IntPtr from, IntPtr to, ref WholeRect rect, int points);
        [DllImport("user32.dll", EntryPoint = "IsWindowVisible")] private static extern bool WholeVisible(IntPtr h);

        private static string WholeText(WholeRect r)
        {
            return r.Left + "," + r.Top + "," + r.Right + "," + r.Bottom;
        }

        internal static int ListWholeRun(string answersPath, string outPath)
        {
            Theme.Opened = "light";
            Design.Opened = "soft";
            Palette.AdoptDesign("soft");
            Palette.Adopt(Theme.Current("light"));
            var job = Json.Parse(File.ReadAllText(answersPath, new UTF8Encoding(false))) as Dictionary<string, object>;
            renderAnswers = Items(job, "answers");
            // The first snapshot held back until the first switch is over: the window as a slow first start leaves it.
            var snapshotGo = new ManualResetEvent(false);
            PersistentBridge.Answers = delegate(string command, string argument)
            {
                if (command == "dashboard") snapshotGo.WaitOne(30000);
                return RenderAnswer(command, argument);
            };
            DialogAnswers = delegate { return false; };
            string nowhere = Path.Combine(Path.GetTempPath(), "car-list-whole-nowhere");
            var form = new SettingsForm(new PersistentBridge(nowhere, new Bridge(nowhere)), RenderAnswer("strings", null), null);
            form.StartPosition = FormStartPosition.Manual;
            form.Location = new Point(-30000, -30000);
            form.placedBounds = Rectangle.Empty;
            IntPtr h = form.Handle;
            PassSetLong(h, -20, (IntPtr)(PassGetLong(h, -20).ToInt64() | 0x80 | 0x08000000));   // tool window, no activate
            int cloak = 1;
            bool cloaked = PassCloak(h, 13, ref cloak, 4) == 0;                                     // DWMWA_CLOAK
            form.OnLoad(EventArgs.Empty);
            PassShowWindow(h, 4);
            form.OnShown(EventArgs.Empty);
            form.placedBounds = Rectangle.Empty;
            PassPump(20000, delegate { return form.settingsRead; });
            if (cloaked)
            {
                Point at = Screen.PrimaryScreen.WorkingArea.Location;
                PassPlace(h, IntPtr.Zero, at.X, at.Y, 0, 0, 0x0001 | 0x0004 | 0x0010);
            }
            PassPump(300, null);
            var said = new Dictionary<string, object>();
            said["cloaked"] = cloaked;
            said["snapshot_before_first_switch"] = form.snapshot != null;

            var paints = new List<object>();
            bool pressing = false;
            int held = 0;
            Dictionary<string, object> open = null;
            PassHookProc hook = delegate(int code, IntPtr w, IntPtr l)
            {
                if (code >= 0 && pressing)
                {
                    var sent = (PassSent)Marshal.PtrToStructure(l, typeof(PassSent));
                    // The state: as the page host turns composited for the pass, no list on screen waits to be painted - its
                    // header (a window of its own) still does. Whatever path leaves a list so, the pass must paint it whole.
                    if (sent.Message == 0x007D && sent.Window == form.pageHost.Handle && sent.WParam.ToInt64() == -20 &&
                        (PassGetLong(sent.Window, -20).ToInt64() & 0x02000000) != 0)
                    {
                        var lists = new List<SoftList>();
                        PassLists(form, lists);
                        foreach (SoftList list in lists)
                            if (list.IsHandleCreated && WholeVisible(list.Handle) && WholeValidate(list.Handle, IntPtr.Zero)) held++;
                    }
                    if (sent.Message == 0x000F)
                    {
                        var list = Control.FromHandle(sent.Window) as SoftList;
                        if (list != null && form.Contains(list))
                        {
                            var paint = new Dictionary<string, object>();
                            paint["list"] = list.AccessibleName ?? "";
                            paint["composited"] = PassComposited(sent.Window);
                            paint["rows"] = (double)list.Items.Count;
                            WholeRect waits;
                            paint["update"] = WholeUpdate(sent.Window, out waits, false) ? WholeText(waits) : "";
                            // What of the list shows: its client inside its clip (SoftListHost hides its own scroll bars).
                            WholeRect shows, clip;
                            WholeClient(sent.Window, out shows);
                            WholeClient(list.Parent.Handle, out clip);
                            WholeMap(list.Parent.Handle, sent.Window, ref clip, 2);
                            shows.Left = Math.Max(shows.Left, clip.Left);
                            shows.Top = Math.Max(shows.Top, clip.Top);
                            shows.Right = Math.Min(shows.Right, clip.Right);
                            shows.Bottom = Math.Min(shows.Bottom, clip.Bottom);
                            paint["shows"] = WholeText(shows);
                            paint["whole"] = waits.Left <= shows.Left && waits.Top <= shows.Top &&
                                             waits.Right >= shows.Right && waits.Bottom >= shows.Bottom &&
                                             (string)paint["update"] != "";
                            paint["own_before"] = (double)list.OwnPaints;
                            paints.Add(paint);
                            open = paint;
                        }
                    }
                }
                return PassNextHook(IntPtr.Zero, code, w, l);
            };
            PassRetProc afterPaint = delegate(int code, IntPtr w, IntPtr l)
            {
                if (code >= 0 && pressing && open != null)
                {
                    var sent = (PassSentRet)Marshal.PtrToStructure(l, typeof(PassSentRet));
                    var list = sent.Message == 0x000F ? Control.FromHandle(sent.Window) as SoftList : null;
                    if (list != null && form.Contains(list))
                    {
                        open["answered_itself"] = list.OwnPaints > (double)open["own_before"];
                        open = null;
                    }
                }
                return PassNextHook(IntPtr.Zero, code, w, l);
            };
            IntPtr hooked = PassSetHook(4, hook, IntPtr.Zero, PassThreadId());                     // WH_CALLWNDPROC
            IntPtr hookedAfter = PassSetHook(12, afterPaint, IntPtr.Zero, PassThreadId());         // WH_CALLWNDPROCRET
            said["hooked"] = hooked != IntPtr.Zero && hookedAfter != IntPtr.Zero;
            var presses = new List<object>();
            try
            {
                foreach (string name in new[] { "history", "pending", "history" })
                {
                    var press = new Dictionary<string, object>();
                    press["page"] = name;
                    press["snapshot"] = form.snapshot != null;
                    press["built"] = form.pages.ContainsKey(name);
                    int from = paints.Count, heldBefore = held;
                    pressing = true;
                    try { form.navButtons[name].PerformClick(); }
                    finally { pressing = false; }
                    press["shown"] = form.currentPage;
                    press["held"] = (double)(held - heldBefore);
                    press["paints"] = paints.GetRange(from, paints.Count - from);
                    var lists = new List<SoftList>();
                    PassLists(form, lists);
                    var shownLists = new List<object>();
                    foreach (SoftList list in lists)
                        if (list.IsHandleCreated && list.Visible) shownLists.Add(list.AccessibleName ?? "");
                    press["shown_lists"] = shownLists;
                    presses.Add(press);
                    // The first switch made while the snapshot is held; then the snapshot, and the other switches after it.
                    snapshotGo.Set();
                    PassPump(20000, delegate { return form.snapshot != null && form.bridge.InFlight == 0 && !form.refreshing; });
                    PassPump(300, null);
                }
            }
            finally { PassUnhook(hooked); PassUnhook(hookedAfter); snapshotGo.Set(); }
            GC.KeepAlive(hook);
            GC.KeepAlive(afterPaint);
            said["presses"] = presses;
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
    """The probe compiled once for the module: (failure, folder, exe, answers)."""
    if not _BUILT:
        import advanced_shots
        folder = tempfile.TemporaryDirectory(prefix="car-list-pass-")
        work = Path(folder.name)
        read, _envelope = advanced_shots.read_answers("standard", "base", "en")
        answers = work / "answers.json"
        answers.write_text(json.dumps(advanced_shots.form_answers(read), ensure_ascii=False), encoding="utf-8")
        probe = work / "ListPassProbe.cs"
        probe.write_text(PROBE, encoding="utf-8")
        exe = work / "ListPass.exe"
        built = subprocess.run([str(CSC), "/nologo", "/target:winexe", "/platform:x64", "/out:" + str(exe),
                                "/main:CodexAutoResume.ListPassProbe", "/win32manifest:" + str(ROOT / "gui" / "app.manifest"),
                                "/reference:System.dll", "/reference:System.Drawing.dll", "/reference:System.Windows.Forms.dll",
                                *[str(path) for path in guiscan.sources()], str(probe)],
                               capture_output=True, timeout=600, creationflags=NO_WINDOW)
        _BUILT.update(failure=None if built.returncode == 0 else built.stdout.decode("mbcs", "replace")[-3000:],
                      folder=folder, exe=exe, answers=answers)
    return _BUILT


def _probe_run(mode):
    """One run of the probe in `mode` ("pass": four switches; "whole": the lists made to wait for nothing as each pass
    begins, the first switch with the first snapshot held back): (failure, answer)."""
    built = _probe_built()
    if built["failure"] is not None:
        return built["failure"], {}
    work = Path(built["folder"].name)
    out = work / ("out-%s.json" % mode)
    environment = dict(os.environ, CODEX_HOME=str(work / "no-codex"), LOCALAPPDATA=str(work / "no-local"))
    done = subprocess.run([str(built["exe"]), str(built["answers"]), str(out), mode], capture_output=True, timeout=300,
                          creationflags=NO_WINDOW, env=environment)
    answer = json.loads(out.read_text(encoding="utf-8")) if out.is_file() else {}
    if done.returncode != 0 or "error" in answer or not answer:
        return "the probe failed (exit %d): %s" % (done.returncode, answer.get("error")), answer
    return None, answer


def tearDownModule():
    if _BUILT:
        _BUILT["folder"].cleanup()
        _BUILT.clear()



@unittest.skipUnless(os.name == "nt" and CSC.is_file(), "needs Windows and the in-box C# compiler")
class ListPassTests(unittest.TestCase):
    """The real window: History and Pending pressed in turn, each list's paints in the switch read as they come."""

    @classmethod
    def setUpClass(cls):
        cls.failure, cls.answer = _probe_run("pass")

    def setUp(self):
        if self.failure:
            self.fail(self.failure)

    def test_each_press_showed_its_page(self):
        self.assertTrue(self.answer["hooked"])
        self.assertEqual([press["shown"] for press in self.answer["presses"]], ["history", "pending", "history", "pending"])

    def test_every_list_paint_inside_the_composited_pass_is_answered_by_the_list_with_its_rows(self):
        inside = [paint for paint in self.answer["paints"] if paint["composited"]]
        self.assertTrue(inside, "the switches painted their lists inside the composited pass: %r" % self.answer["paints"][:6])
        names = {paint["list"] for paint in inside}
        self.assertGreaterEqual(len(names), 2, "History's list and Pending's both painted in a switch: %r" % sorted(names))
        left = [paint for paint in inside if not paint.get("answered_itself")]
        self.assertEqual(left, [], "a list's paint left to the ListView inside the composited pass puts nothing of its body "
                                   "into the pass - black for that frame: %r" % left[:4])
        for paint in inside:
            with self.subTest(paint["list"]):
                # Its rows drawn into its own buffer in that paint: every cell of the rows it shows.
                if paint["rows"] > 0:
                    self.assertGreater(paint["cells"], 0, "the rows drawn in the paint itself: %r" % paint)

    def test_after_each_press_every_shown_list_was_painted_by_the_press(self):
        # The pass leaves every control it painted to be painted once more, ordinarily, after it (EndPaint inside a
        # composited pass marks the window again - measured, for every child alike): what a person sees in between is the
        # pass's buffer, which the list's own paint filled.
        for press in self.answer["presses"]:
            with self.subTest(press["page"]):
                names = {one["list"] for one in press["shown_lists"]}
                self.assertTrue(names, "a list shown after the switch to %s" % press["page"])
                painted = {paint["list"] for paint in self.answer["paints"] if paint["composited"] and paint.get("answered_itself")}
                self.assertLessEqual(names, painted)


@unittest.skipUnless(os.name == "nt" and CSC.is_file(), "needs Windows and the in-box C# compiler")
class ListWholeTests(unittest.TestCase):
    """The real window, its first snapshot held back: History pressed first (the page built in the click, its skeleton
    waiting), then the snapshot let in, then Pending and History. As each pass begins (the page host turned composited),
    every list on screen is made to wait for nothing - its header still waits - the state the beta.2 live check's black
    History body (V8b SK1, the Dashboard the update opened) points to. The pass must still paint every shown list whole,
    by itself."""

    @classmethod
    def setUpClass(cls):
        cls.failure, cls.answer = _probe_run("whole")

    def setUp(self):
        if self.failure:
            self.fail(self.failure)

    def test_the_first_switch_came_before_the_first_snapshot_and_every_press_showed_its_page(self):
        self.assertTrue(self.answer["hooked"])
        presses = self.answer["presses"]
        self.assertEqual([press["shown"] for press in presses], ["history", "pending", "history"])
        self.assertFalse(presses[0]["snapshot"], "the first switch made while the first snapshot is held back")
        self.assertFalse(presses[0]["built"], "the History page built in the first switch's click")
        self.assertTrue(presses[1]["snapshot"])

    def test_each_pass_began_with_the_shown_lists_waiting_for_nothing(self):
        for press in self.answer["presses"]:
            with self.subTest(press["page"]):
                self.assertGreater(press["held"], 0, "a shown list made to wait for nothing as the pass began: %r" % press)

    def test_every_shown_list_is_painted_whole_by_itself_inside_its_press_pass(self):
        for index, press in enumerate(self.answer["presses"]):
            with self.subTest("%d %s" % (index, press["page"])):
                self.assertTrue(press["shown_lists"], "a list shown after the switch to %s" % press["page"])
                for name in press["shown_lists"]:
                    inside = [paint for paint in press["paints"] if paint["list"] == name and paint["composited"]]
                    self.assertTrue(inside, "%s painted inside the pass of the switch to %s - a list the pass leaves out "
                                            "keeps what the buffer held, black: %r" % (name, press["page"], press["paints"]))
                    whole = [paint for paint in inside if paint["whole"] and paint.get("answered_itself")]
                    self.assertTrue(whole, "%s painted whole (all it shows waiting, %s) by itself in the pass: %r"
                                           % (name, inside[0]["shows"], inside))


if __name__ == "__main__":
    unittest.main()
