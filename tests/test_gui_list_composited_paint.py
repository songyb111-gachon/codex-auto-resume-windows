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
around it how many of its cells were drawn and whether it answered the paint itself - messages and counts, no pixels. GUI test module (it shows a window, cloaked): run on
its own, through gui_lock.sh.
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
            try { return SettingsForm.ListPassRun(argv[0], argv[1]); }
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
    }
}
"""


@unittest.skipUnless(os.name == "nt" and CSC.is_file(), "needs Windows and the in-box C# compiler")
class ListPassTests(unittest.TestCase):
    """The real window: History and Pending pressed in turn, each list's paints in the switch read as they come."""

    @classmethod
    def setUpClass(cls):
        import advanced_shots
        cls.folder = tempfile.TemporaryDirectory(prefix="car-list-pass-")
        work = Path(cls.folder.name)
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
        cls.failure = None if built.returncode == 0 else built.stdout.decode("mbcs", "replace")[-3000:]
        cls.answer = {}
        if cls.failure is None:
            out = work / "out.json"
            environment = dict(os.environ, CODEX_HOME=str(work / "no-codex"), LOCALAPPDATA=str(work / "no-local"))
            done = subprocess.run([str(exe), str(answers), str(out)], capture_output=True, timeout=300,
                                  creationflags=NO_WINDOW, env=environment)
            cls.answer = json.loads(out.read_text(encoding="utf-8")) if out.is_file() else {}
            if done.returncode != 0 or "error" in cls.answer or not cls.answer:
                cls.failure = "the probe failed (exit %d): %s" % (done.returncode, cls.answer.get("error"))

    @classmethod
    def tearDownClass(cls):
        cls.folder.cleanup()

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


if __name__ == "__main__":
    unittest.main()
