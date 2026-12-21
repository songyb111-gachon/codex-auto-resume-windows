// The fast check's actions on what shows itself (plans/v0628-fastcheck, part E): the window's tips, menus, lists, confetti, fades,
// taskbar mark and dialogs are windows of Windows' own that no offscreen parent holds. They are shown on a desktop of this
// check's own, which is never switched to: nothing drawn there is on any screen, and no key or pointer reaches it.
//
// The check starts itself again with that desktop named in STARTUPINFO, so every thread of the process, whoever starts it, has
// it from its first moment. Nothing is shown before Proved has read the desktop's name back and put the smallest window there
// is on it, seen it listed there and seen nothing of this process on the person's desktop; that last is asked again after
// every repetition. Where any of it cannot be proved the check ends with an error and shows nothing more.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Forms;

namespace CodexAutoResume
{
    internal static class RepeatDesktop
    {
        private const string Variable = "CAR_REPEAT_DESKTOP";

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        private struct StartupInfo
        {
            internal int Size;
            internal string Reserved, Desktop, Title;
            internal int X, Y, Width, Height, CharsX, CharsY, Fill, Flags;
            internal short Show, Reserved2;
            internal IntPtr Reserved3, Input, Output, Error;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct ProcessInformation { internal IntPtr Process, Thread; internal int ProcessId, ThreadId; }

        private delegate bool EachWindow(IntPtr window, IntPtr unused);

        [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern IntPtr CreateDesktopW(string name, IntPtr device, IntPtr mode, int flags, uint access, IntPtr security);
        [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern IntPtr OpenDesktopW(string name, int flags, bool inherit, uint access);
        [DllImport("user32.dll")]
        private static extern bool CloseDesktop(IntPtr desktop);
        [DllImport("user32.dll")]
        private static extern IntPtr GetThreadDesktop(int thread);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        private static extern bool GetUserObjectInformationW(IntPtr handle, int what, StringBuilder text, int bytes, out int needed);
        [DllImport("user32.dll", SetLastError = true)]
        private static extern bool EnumDesktopWindows(IntPtr desktop, EachWindow each, IntPtr unused);
        [DllImport("user32.dll")]
        private static extern int GetWindowThreadProcessId(IntPtr window, out int process);
        [DllImport("user32.dll")]
        private static extern bool ShowWindow(IntPtr window, int command);
        [DllImport("kernel32.dll")]
        private static extern int GetCurrentThreadId();
        [DllImport("kernel32.dll")]
        private static extern int GetCurrentProcessId();
        [DllImport("kernel32.dll")]
        private static extern IntPtr GetStdHandle(int which);
        [DllImport("kernel32.dll")]
        private static extern bool SetHandleInformation(IntPtr handle, int mask, int flags);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern bool CreateProcessW(string program, StringBuilder line, IntPtr process, IntPtr thread, bool inherit, uint flags,
                                                  IntPtr environment, string folder, ref StartupInfo startup, out ProcessInformation made);
        [DllImport("kernel32.dll")]
        private static extern int WaitForSingleObject(IntPtr handle, int milliseconds);
        [DllImport("kernel32.dll")]
        private static extern bool GetExitCodeProcess(IntPtr process, out int code);
        [DllImport("kernel32.dll")]
        private static extern bool CloseHandle(IntPtr handle);
        [DllImport("kernel32.dll")]
        private static extern IntPtr CreateJobObjectW(IntPtr security, IntPtr name);
        [DllImport("kernel32.dll")]
        private static extern bool SetInformationJobObject(IntPtr job, int what, IntPtr information, int size);
        [DllImport("kernel32.dll")]
        private static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);
        [DllImport("kernel32.dll")]
        private static extern int ResumeThread(IntPtr thread);

        private const uint All = 0x000F01FF, Reads = 0x0041;        // GENERIC_ALL's own for a desktop; DESKTOP_READOBJECTS | DESKTOP_ENUMERATE

        /// Whether this process is the one on the desktop of its own.
        internal static bool Here { get { return Environment.GetEnvironmentVariable(Variable) != null; } }

        /// This program again, on a desktop of its own, and what it ended with. It ends with this process: it is in a job.
        internal static int Run(string[] args)
        {
            string name = "CarRepeat-" + GetCurrentProcessId();
            IntPtr desktop = CreateDesktopW(name, IntPtr.Zero, IntPtr.Zero, 0, All, IntPtr.Zero);
            if (desktop == IntPtr.Zero) throw new InvalidOperationException("no desktop of its own: " + Marshal.GetLastWin32Error());
            IntPtr job = CreateJobObjectW(IntPtr.Zero, IntPtr.Zero);
            // JOBOBJECT_EXTENDED_LIMIT_INFORMATION, 144 bytes on x64: LimitFlags at 16, KILL_ON_JOB_CLOSE.
            IntPtr limit = Marshal.AllocHGlobal(144);
            for (int at = 0; at < 144; at++) Marshal.WriteByte(limit, at, 0);
            Marshal.WriteInt32(limit, 16, 0x2000);
            if (!SetInformationJobObject(job, 9, limit, 144)) throw new InvalidOperationException("no job");
            var startup = new StartupInfo { Desktop = "WinSta0\\" + name, Flags = 0x100 };
            startup.Size = Marshal.SizeOf(typeof(StartupInfo));
            startup.Input = GetStdHandle(-10);
            startup.Output = GetStdHandle(-11);
            startup.Error = GetStdHandle(-12);
            foreach (IntPtr each in new[] { startup.Input, startup.Output, startup.Error }) SetHandleInformation(each, 1, 1);
            Environment.SetEnvironmentVariable(Variable, name);
            var line = new StringBuilder("\"" + Application.ExecutablePath + "\"");
            foreach (string arg in args) line.Append(" \"").Append(arg).Append('"');
            ProcessInformation made;
            // CREATE_NO_WINDOW | CREATE_SUSPENDED: in its job before it has run anything.
            if (!CreateProcessW(Application.ExecutablePath, line, IntPtr.Zero, IntPtr.Zero, true, 0x08000004, IntPtr.Zero, null, ref startup, out made))
                throw new InvalidOperationException("not started on its desktop: " + Marshal.GetLastWin32Error());
            AssignProcessToJobObject(job, made.Process);
            ResumeThread(made.Thread);
            WaitForSingleObject(made.Process, -1);
            int code;
            GetExitCodeProcess(made.Process, out code);
            CloseHandle(made.Thread);
            CloseHandle(made.Process);
            CloseDesktop(desktop);
            return code;
        }

        private static string NameOf(IntPtr desktop)
        {
            var name = new StringBuilder(256);
            int needed;
            if (!GetUserObjectInformationW(desktop, 2, name, 512, out needed)) throw new InvalidOperationException("a desktop without a name");
            return name.ToString();
        }

        /// This process's windows on a desktop.
        private static List<IntPtr> Mine(IntPtr desktop)
        {
            var found = new List<IntPtr>();
            int me = GetCurrentProcessId();
            EachWindow each = delegate(IntPtr window, IntPtr unused)
            {
                int process;
                GetWindowThreadProcessId(window, out process);
                if (process == me) found.Add(window);
                return true;
            };
            EnumDesktopWindows(desktop, each, IntPtr.Zero);
            GC.KeepAlive(each);
            return found;
        }

        /// Nothing of this process's on the desktop a person sees.
        internal static void NothingThere()
        {
            IntPtr seen = OpenDesktopW("Default", 0, false, Reads);
            if (seen == IntPtr.Zero) throw new InvalidOperationException("the person's desktop cannot be read: " + Marshal.GetLastWin32Error());
            try
            {
                int mine = Mine(seen).Count;
                if (mine != 0) throw new InvalidOperationException(mine + " windows of this check are on the person's desktop");
            }
            finally { CloseDesktop(seen); }
        }

        internal static void Proved()
        {
            string wanted = Environment.GetEnvironmentVariable(Variable);
            IntPtr own = GetThreadDesktop(GetCurrentThreadId());
            string name = NameOf(own);
            if (string.IsNullOrEmpty(wanted) || !wanted.StartsWith("CarRepeat-", StringComparison.Ordinal) || name != wanted)
                throw new InvalidOperationException("the desktop is " + name + ", not its own");
            var smallest = new NativeWindow();
            smallest.CreateHandle(new CreateParams { X = 0, Y = 0, Width = 1, Height = 1, Style = unchecked((int)0x80000000), ExStyle = 0x08000080 });
            ShowWindow(smallest.Handle, 4);
            // Listed there, beside the input method's own window, which Windows gives a thread at its first.
            bool there = Mine(own).Contains(smallest.Handle);
            NothingThere();
            smallest.DestroyHandle();
            if (!there) throw new InvalidOperationException("the smallest window is not on its own desktop");
        }
    }

    internal sealed partial class SettingsForm
    {
        /// The window's actions that do their work off its own thread and end by writing what came of it, by the buttons' own code.
        internal Dictionary<string, Action> RepeatActions()
        {
            return new Dictionary<string, Action>(StringComparer.Ordinal)
            {
                // No core stands beside this program, so the repair says what is missing and starts nothing.
                { "repair", Repair },
                { "compatibility refreshed", RefreshCompatibility },
                { "started", StartWatcher },
                { "settings watched", delegate { settingsStamp = -1; WatchSettings(); } },
            };
        }

        internal bool RepeatStarting { get { return starting; } }
        internal SoftTextArea RepeatConversation { get { return conversationArea; } }
        internal SoftTextArea RepeatOnce { get { return onceWordsArea; } }
    }

    /// What shows itself, shown and gone: each one's own timer begun by its own code and waited for to its end.
    internal sealed class RepeatShown : RepeatTimed
    {
        // Four steps are too few to tell this action's own movement from growth: Windows' heap climbs and falls by itself here
        // (repeatcheck.py HELD). It is judged over the whole stretch, and by two more where that rose.
        internal override bool SampleHeaps { get { return false; } }

        private SoftDialog ground;
        private SoftCombo combo;
        private Label label;
        private SoftTip tip;
        private SoftDayScene scene;
        private TaskbarMark mark;
        private int answers;

        internal override void Start(Dictionary<string, object> task)
        {
            RepeatDesktop.Proved();
            base.Start(task);
        }

        protected override void Begin()
        {
            Open(FormAt(0));
            Visit("settings");
            SettingsForm.DialogAnswers = delegate { answers++; return true; };
            Soft.WindowsAnimates = delegate { return true; };
            TaskbarMark.BatterySaverOn = delegate { return false; };
            TaskbarMark.SessionLockedOn = delegate { return false; };
            ground = new SoftDialog { Text = "The ground", ClientSize = new Size(500, 400), StartPosition = FormStartPosition.Manual, Titled = true };
            label = new Label { Text = "a label", Bounds = new Rectangle(20, 80, 100, 20) };
            combo = new SoftCombo { Bounds = new Rectangle(20, 120, 200, 30) };
            combo.Items.AddRange(new object[] { "one", "two", "three" });
            ground.Controls.Add(label);
            ground.Controls.Add(combo);
            combo.SelectedIndex = 1;
            tip = new SoftTip();
            tip.SetToolTip(label, "what the label says");
            scene = new SoftDayScene();
            ground.Controls.Add(scene);
            ground.Show();
            Opaque(ground, "the ground");
            ground.CaptionHost.Scene = scene;
            mark = new TaskbarMark(ground);
            RepeatDesktop.NothingThere();
        }

        private void Opaque(SoftDialog dialog, string name)
        {
            Until(name, () => dialog.PaintedBeforeSeen && Held(typeof(SoftDialog), dialog, "fade") == null && Held(typeof(SoftDialog), dialog, "uncloak") == null);
        }

        private static Func<bool> Still(Type type, object one)
        {
            var timer = (Timer)Held(type, one, "timer");
            return () => !timer.Enabled;
        }

        internal override void Once(int i)
        {
            Tip();
            Menu();
            List();
            Burst();
            Frame();
            Taskbar();
            foreach (KeyValuePair<string, Func<Form>> dialog in Form.RepeatDialogs()) Dialog(dialog.Key, dialog.Value);
            foreach (KeyValuePair<string, Action> action in Form.RepeatActions())
            {
                int answered = answers;
                action.Value();
                Form.RepeatPump();
                Until(action.Key, () => !Form.RepeatStarting);
                Form.RepeatPump();
                if (action.Key == "repair" && answers != answered + 2) throw new InvalidOperationException("the repair asked and said " + (answers - answered));
                Did(action.Key);
            }
            RepeatDesktop.NothingThere();
        }

        private void Tip()
        {
            tip.Open(label, "what the label says", new Size(120, 16));
            SoftTipWindow card = tip.Card;
            Ticks("tip", typeof(SoftTipWindow), card, "timer", () => { }, Still(typeof(SoftTipWindow), card));
            TickNow(typeof(SoftTip), tip, "popDown");
            if (tip.Card != null) throw new InvalidOperationException("the tip is still there after its time");
            Gone("tip gone");
        }

        private void Gone(string name)
        {
            if (SoftLayerFade.Live == 0) throw new InvalidOperationException(name + ": nothing faded");
            Until(name, () => SoftLayerFade.Live == 0);
            Did(name);
        }

        private void Menu()
        {
            // No window is the active one on a desktop that is never switched to, where a menu would close at once.
            using (var menu = new SoftMenu { AutoClose = false })
            {
                for (int item = 0; item < 4; item++) menu.Items.Add("item " + item);
                menu.Show(ground, new Point(10, 60));
                object layer = Held(typeof(SoftMenu), menu, "layer");
                Ticks("menu", typeof(SoftMenuLayer), layer, "timer", () => { }, Still(typeof(SoftMenuLayer), layer));
                menu.Close();
                Gone("menu gone");
            }
        }

        private void List()
        {
            combo.OpenList(true);
            SoftDropList list = combo.DropList;
            Ticks("list", typeof(SoftDropList), list, "timer", () => { }, Still(typeof(SoftDropList), list));
            combo.CloseList();
            Until("list gone", () => Held(typeof(SoftCombo), combo, "fading") == null);
            Did("list gone");
        }

        private void Burst()
        {
            var burst = new ConfettiBurst(new Random(7), new PointF(150, 150), 1f, ConfettiBurst.Colours());
            var layer = new ConfettiLayer(ground, new Rectangle(0, 0, 300, 200), burst);
            Ticks("confetti", typeof(ConfettiLayer), layer, "timer", layer.Start, () => !layer.Running);
        }

        private void Frame()
        {
            ChromeHost host = ground.CaptionHost;
            CaptionButton close = host.CloseButton;
            FieldInfo hover = typeof(CaptionButton).GetField("hover", BindingFlags.Instance | BindingFlags.NonPublic);
            hover.SetValue(close, true);
            host.Hovered(close, true);
            Until("caption tip", () => Held(typeof(ChromeHost), host, "tip") != null);
            hover.SetValue(close, false);
            host.Hovered(close, false);
            Did("caption tip");
            Ticks("scene beat", typeof(ChromeHost), host, "sceneBeat", () => scene.Place(true, "christmas", 0, 0, 200, 60, 1.0, 16), () => true);
            scene.Place(false, null, 0, 0, 0, 0, 1.0, 0);
            Until("scene beat", () => !((Timer)Held(typeof(ChromeHost), host, "sceneBeat")).Enabled);
        }

        private void Taskbar()
        {
            foreach (string light in new[] { "monitoring", "checking" })
                Ticks("taskbar mark", typeof(TaskbarMark), mark, "timer", () => mark.Follow(light), () => true);
        }

        private void Dialog(string name, Func<Form> build)
        {
            using (var dialog = (SoftDialog)build())
            {
                dialog.StartPosition = FormStartPosition.Manual;
                dialog.Show(ground);
                Opaque(dialog, name);
                SoftTextArea words = name == "conversation message" ? Form.RepeatConversation : name == "once words" ? Form.RepeatOnce : null;
                int asked = Replies.Other;
                if (words != null)
                {
                    // Typed: the question is asked again once the typing has stopped.
                    words.Box.Text += " and on";
                    Until(name + " asked again", () => Replies.Other > asked);
                }
                if (name == "logs")
                {
                    Timer again = Again(dialog);
                    Raised(again);
                    Until(name + " looked again", () => Replies.Other > asked);
                }
                Form.RepeatPump();
                dialog.Close();
            }
            Form.RepeatPump();
            Did(name);
        }

        /// The log search's five-second timer, which nothing but its own handlers hold.
        private static Timer Again(Form dialog)
        {
            foreach (KeyValuePair<string, object> part in RepeatSide.Inside(dialog))
            {
                var several = part.Value as List<object>;
                if (several == null) continue;
                foreach (object one in several)
                {
                    object target = one is Delegate ? ((Delegate)one).Target : null;
                    FieldInfo field = target == null ? null : target.GetType().GetField("again");
                    if (field != null) return (Timer)field.GetValue(target);
                }
            }
            throw new InvalidOperationException("the log search has no timer");
        }

        protected override void End()
        {
            base.End();
            if (mark != null) mark.Dispose();
            if (tip != null) tip.Dispose();
            if (ground != null) ground.Dispose();
            ground = null;
            SettingsForm.DialogAnswers = null;
            Soft.WindowsAnimates = delegate { return false; };
        }
    }
}
