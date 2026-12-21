// The fast check's actions on the Dashboard's side (tests/repeatcheck/RepeatCheck.cs; stage 2): the window as the pictures'
// render mode builds it (src/gui/WindowRender.cs OpenForRender) - never a top-level window, a child of Windows' parking window,
// which is never on the screen - answered from canned replies in place of the bridge (PersistentBridge.Answers), so no
// process is started and no installation read.
//
// A reply is text each time it is asked for, read and parsed as PersistentBridge.Ask does it: a StreamReader's
// ReadLineAsync, then Json.Parse. The window's one-second clock is its own timer, stopped, whose Tick is raised here: five
// of them are the refresh a person's window makes every five seconds. Its moment is Mirror.HeldNow, moved a second a tick.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Text;
using System.Windows.Forms;

namespace CodexAutoResume
{
    internal static partial class RepeatSide
    {
        internal static Dictionary<string, object> Read(string text) { return (Dictionary<string, object>)Json.Parse(text); }
        // System.Drawing's own objects: no count of them exists, and one left behind is ended by the collection.
        internal static long GdipObjects { get { return 0; } }

        /// What shows itself is done on a desktop of its own (RepeatDesktop.cs).
        internal static int? Elsewhere(string[] args)
        {
            return args[1] == "shown" && !RepeatDesktop.Here ? (int?)RepeatDesktop.Run(args) : null;
        }

        internal static RepeatAction Make(string name)
        {
            // As Main does, before anything of the window's is touched (the first walk runs its types' static constructors).
            AppContext.SetSwitch("Switch.UseLegacyAccessibilityFeatures", false);
            AppContext.SetSwitch("Switch.UseLegacyAccessibilityFeatures.2", false);
            AppContext.SetSwitch("Switch.UseLegacyAccessibilityFeatures.3", false);
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.SetUnhandledExceptionMode(UnhandledExceptionMode.CatchException);
            switch (name)
            {
                case "unchanged": return new RepeatRefresh("unchanged");
                case "changed": return new RepeatRefresh("changed");
                case "failed": return new RepeatRefresh("failed");
                case "late": return new RepeatRefresh("late");
                case "pages": return new RepeatPages();
                case "opened": return new RepeatOpened();
                case "facts": return new RepeatFacts();
                case "closed": return new RepeatClosed();
                case "widgets": return new RepeatWidgets();
                case "questions": return new RepeatQuestions();
                case "mixed": return new RepeatWindowMixed();
                case "shown": return new RepeatShown();
            }
            RepeatAction edition = null;
            EditionAction(name, ref edition);
            if (edition != null) return edition;
            throw new ArgumentException("no action " + name);
        }

        /// An action of the advanced edition's own (RepeatAdvanced.cs).
        static partial void EditionAction(string name, ref RepeatAction action);

        /// What Windows Forms itself holds for this thread and process: the message filters, what waits for an idle turn, and
        /// what listens to the system's own events.
        internal static IEnumerable<KeyValuePair<string, object>> Roots()
        {
            const BindingFlags any = BindingFlags.Static | BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public;
            Type contexts = typeof(Application).GetNestedType("ThreadContext", BindingFlags.NonPublic);
            object context = contexts.GetMethod("FromCurrent", any).Invoke(null, null);
            foreach (string name in new[] { "messageFilters", "idleHandler", "threadExceptionHandler" })
            {
                object held = contexts.GetField(name, any).GetValue(context);
                var several = held as Delegate;
                if (several != null) held = new List<object>(several.GetInvocationList());
                var filters = held as System.Collections.ArrayList;
                if (filters != null) held = new List<object>(filters.ToArray());
                yield return new KeyValuePair<string, object>("Application." + name, held);
            }
            var handlers = typeof(Microsoft.Win32.SystemEvents).GetField("_handlers", any).GetValue(null) as System.Collections.IDictionary;
            var listening = new List<object>();
            if (handlers != null)
                foreach (object each in handlers.Values)
                    foreach (object one in (System.Collections.IEnumerable)each)
                        listening.Add(one.GetType().GetField("_delegate", any).GetValue(one));
            yield return new KeyValuePair<string, object>("SystemEvents", listening);
        }

        private static readonly FieldInfo TimerTick = typeof(Timer).GetField("onTimer", BindingFlags.Instance | BindingFlags.NonPublic);
        private static readonly FieldInfo Head = typeof(System.ComponentModel.EventHandlerList).GetField("head", BindingFlags.Instance | BindingFlags.NonPublic);
        private static readonly PropertyInfo Events = typeof(System.ComponentModel.Component).GetProperty("Events", BindingFlags.Instance | BindingFlags.NonPublic);

        /// What Windows Forms holds of the window's own: a control's children, a list's rows, and everything that listens.
        internal static IEnumerable<KeyValuePair<string, object>> Inside(object value)
        {
            var control = value as Control;
            if (control != null)
            {
                var children = new object[control.Controls.Count];
                control.Controls.CopyTo(children, 0);
                yield return new KeyValuePair<string, object>(".Controls", children);
            }
            var list = value as ListView;
            if (list != null && !list.VirtualMode)
            {
                var rows = new List<object>();
                foreach (ListViewItem row in list.Items) rows.Add(row.Tag);
                yield return new KeyValuePair<string, object>(".Items", rows);
            }
            var timer = value as Timer;
            if (timer != null && TimerTick != null)
            {
                // A timer keeps its Tick in a field of its own, not among its events.
                var tick = (Delegate)TimerTick.GetValue(timer);
                if (tick != null) yield return new KeyValuePair<string, object>(".{tick}", new List<object>(tick.GetInvocationList()));
            }
            var component = value as System.ComponentModel.Component;
            if (component != null && Head != null && Events != null)
            {
                object entry = Head.GetValue(Events.GetValue(component, null));
                var listening = new List<object>();
                while (entry != null)
                {
                    Type type = entry.GetType();
                    object handler = type.GetField("handler", BindingFlags.Instance | BindingFlags.NonPublic).GetValue(entry);
                    if (handler != null) listening.AddRange(((Delegate)handler).GetInvocationList());
                    entry = type.GetField("next", BindingFlags.Instance | BindingFlags.NonPublic).GetValue(entry);
                }
                yield return new KeyValuePair<string, object>(".{events}", listening);
            }
        }
    }

    /// Bytes handed out on this thread so far (GC.GetAllocatedBytesForCurrentThread, there in .NET Framework 4.8's runtime
    /// and not in the reference assemblies csc compiles against): a step's own bytes, not those of the thread beside it.
    internal static class RepeatBytes
    {
        private static readonly Func<long> Mine = (Func<long>)Delegate.CreateDelegate(typeof(Func<long>),
            typeof(GC).GetMethod("GetAllocatedBytesForCurrentThread", BindingFlags.Static | BindingFlags.Public));

        internal static long Now() { return Mine(); }
    }

    /// The bridge's replies, as lines of text read and parsed the way the window's own bridge reads a process's output.
    internal sealed class RepeatReplies
    {
        private sealed class Line : Stream
        {
            internal byte[] Bytes = new byte[0];
            private int at;
            internal void Give(byte[] bytes) { Bytes = bytes; at = 0; }
            public override bool CanRead { get { return true; } }
            public override bool CanSeek { get { return false; } }
            public override bool CanWrite { get { return false; } }
            public override long Length { get { throw new NotSupportedException(); } }
            public override long Position { get { throw new NotSupportedException(); } set { throw new NotSupportedException(); } }
            public override void Flush() { }
            public override long Seek(long offset, SeekOrigin origin) { throw new NotSupportedException(); }
            public override void SetLength(long value) { throw new NotSupportedException(); }
            public override void Write(byte[] buffer, int offset, int count) { throw new NotSupportedException(); }
            public override int Read(byte[] buffer, int offset, int count)
            {
                // A pipe hands over 4 KiB at the most at a time.
                int some = Math.Min(Math.Min(count, 4096), Bytes.Length - at);
                Buffer.BlockCopy(Bytes, at, buffer, offset, some);
                at += some;
                return some;
            }
            /// There at once. The base class hands each read to a worker of the pool, and on a machine of few processors the
            /// window's reads wait for this one's answer on every worker there is. With seven reads at once and four processors
            /// the first answer took 4 s in a probe, not 0.1. The product's own pipe does the same; that is not for this check.
            public override System.Threading.Tasks.Task<int> ReadAsync(byte[] buffer, int offset, int count, System.Threading.CancellationToken stop)
            {
                return System.Threading.Tasks.Task.FromResult(Read(buffer, offset, count));
            }
        }

        private readonly Dictionary<string, byte[]> lines = new Dictionary<string, byte[]>(StringComparer.Ordinal);
        private readonly Line pipe = new Line();
        private readonly StreamReader reader;
        private readonly PersistentBridge reading = new PersistentBridge(null, null);
        private readonly object gate = new object();
        internal readonly SortedSet<string> Missing = new SortedSet<string>(StringComparer.Ordinal);
        /// The next `dashboard` reply in place of the form's own; null for that.
        internal byte[] Next;
        internal bool Fail;
        internal System.Threading.ManualResetEvent Hold;
        internal int Asked;
        /// Answers to anything but `dashboard`.
        internal int Other;
        /// Set as each `dashboard` reply is handed back.
        internal readonly System.Threading.AutoResetEvent Answered = new System.Threading.AutoResetEvent(false);
        /// Bytes handed out reading the dashboard's reply's text and parsing it.
        internal long ReadBytes, ParseBytes;

        internal RepeatReplies() { reader = new StreamReader(pipe, Encoding.UTF8); }

        internal static byte[] Bytes(object text) { return new UTF8Encoding(false).GetBytes((string)text + "\n"); }

        internal void Adopt(List<object> answers)
        {
            lines.Clear();
            foreach (object one in answers)
            {
                var answer = (Dictionary<string, object>)one;
                lines[(string)answer["key"]] = Bytes(answer["line"]);
            }
        }

        private static long Handed() { return RepeatBytes.Now(); }

        internal Dictionary<string, object> Answer(string command, string argument)
        {
            bool dashboard = command == "dashboard";
            if (dashboard)
            {
                System.Threading.ManualResetEvent hold = Hold;
                if (hold != null) hold.WaitOne();
            }
            lock (gate)
            {
                if (dashboard) Asked++;
                else Other++;
                if (dashboard && Fail) throw new TimeoutException("the local service did not answer");
                byte[] line;
                if (dashboard && Next != null) line = Next;
                else if (!lines.TryGetValue(command + " " + (argument ?? ""), out line) && !lines.TryGetValue(command, out line))
                {
                    Missing.Add(command + " " + argument);
                    return new Dictionary<string, object> { { "ok", false }, { "error", "not answered in the check" } };
                }
                // The process's bytes for the text; the window waits.
                long before = AppDomain.CurrentDomain.MonitoringTotalAllocatedMemorySize;
                pipe.Give(line);
                string text = reader.ReadLineAsync().Result;
                long took = AppDomain.CurrentDomain.MonitoringTotalAllocatedMemorySize - before;
                long read = Handed();
                // As the window reads it (PersistentBridge.Ask), so what that saves is saved here.
                Dictionary<string, object> envelope = reading.Envelope(text, command);
                if (dashboard)
                {
                    ReadBytes += took;
                    ParseBytes += Handed() - read;
                }
                if (dashboard) Answered.Set();
                return (Dictionary<string, object>)envelope["reply"];
            }
        }
    }

    internal sealed partial class SettingsForm
    {
        private static readonly MethodInfo RepeatRaise = typeof(Timer).GetMethod("OnTick", BindingFlags.Instance | BindingFlags.NonPublic);

        /// What Main and RenderFrames set before a window is made, for a window at 100 % on no screen.
        internal static void RepeatReady(string theme, string design)
        {
            Theme.HighContrastOn = delegate { return false; };
            Soft.WindowsAnimates = delegate { return false; };
            Theme.Opened = theme;
            Design.Opened = design;
            Palette.AdoptDesign(design);
            Palette.Adopt(Theme.Current(theme));
            if (!RenderPinned) AdoptRenderScale(new Dictionary<string, object> { { "scale", 1.0 } });
        }

        /// OpenForRender, its clock then stopped: from there on only RepeatTick is a second.
        internal static SettingsForm RepeatOpen(RepeatReplies replies, Action<string> log)
        {
            PersistentBridge.Answers = replies.Answer;
            renderAnswers = new List<object> { new Dictionary<string, object> { { "command", "strings" }, { "reply", replies.Answer("strings", null) } } };
            var writer = new RenderWriter(null);
            SettingsForm form = OpenForRender(writer);
            renderAnswers = null;
            form.clock.Stop();
            form.RepeatPump();
            if (form.TopLevel || form.Parent != null) throw new InvalidOperationException("the window is not the render mode's");
            return form;
        }

        /// One second of the window's clock.
        internal void RepeatTick()
        {
            Mirror.HeldNow += 1;
            RepeatRaise.Invoke(clock, new object[] { EventArgs.Empty });
        }

        internal bool RepeatRefreshing { get { return refreshing; } }
        /// Whether the next second is one that reads the Dashboard again.
        internal bool RepeatReadsNext { get { return (ticks + 1) % 5 == 0; } }
        internal string RepeatPage { get { return currentPage; } }

        /// The window's messages until every answer is in and nothing moves.
        internal void RepeatPump()
        {
            var waited = System.Diagnostics.Stopwatch.StartNew();
            do
            {
                Application.DoEvents();
                Application.RaiseIdle(EventArgs.Empty);
                if (RepeatStill()) return;
                System.Threading.Thread.Sleep(0);
            }
            while (waited.ElapsedMilliseconds < RenderSettleLimit);
            throw new InvalidOperationException("the window did not hold still: " + Unsettled());
        }

        /// Settled, but for what a window whose reads fail never has: a snapshot.
        private bool RepeatStill()
        {
            bool still = true;
            RepeatEditionStill(ref still);
            return still && shown && settingsRead && !readingSettings && !reopening && pendingSchema == null && !buildQueued && busy == 0
                && !refreshing && !loadingStats && !loadingCompat && !readingFailure && !acknowledging && bridge.InFlight == 0
                && Transition.Moving == 0 && (previewTimer == null || !previewTimer.Enabled);
        }

        /// The window's messages as its own loop takes them - each once, and one idle turn after - until it holds still: no
        /// waiting in between, whose own bytes would be counted as the window's.
        internal int RepeatDrain()
        {
            int turns = 0;
            do
            {
                Application.DoEvents();
                Application.RaiseIdle(EventArgs.Empty);
                turns++;
            }
            while (!RepeatStill() && turns < 50);
            return turns;
        }

        internal void RepeatShow(string page)
        {
            bool edition = false;
            RepeatEditionShow(page, ref edition);
            if (!edition) ShowPage(page);
            if (currentPage != page) throw new InvalidOperationException("no page " + page);
        }

        /// A page shown reads the Dashboard again when the last reading is two seconds old by a real clock: never here, where
        /// every reading is a tick's (FiveSeconds), so each turn reads the same number of times.
        internal void RepeatFresh() { snapshotAge.Reset(); }

        private static long RepeatHanded() { return RepeatBytes.Now(); }

        /// The parts of applying the snapshot the window holds, each called again on its own and measured apart (bytes handed
        /// out on this thread), in the order ApplySnapshot calls them, five seconds later - as the next refresh of the same
        /// reply is, whose ages and countdowns are new words; then the whole of it again five seconds on, as the window
        /// takes it.
        internal void RepeatApart(Dictionary<string, long> into)
        {
            var reply = snapshot;
            Mirror.HeldNow += 5;
            long at = RepeatHanded();
            Action<string> step = name =>
            {
                long now = RepeatHanded();
                long had;
                into.TryGetValue(name, out had);
                into[name] = had + now - at;
                at = RepeatHanded();
            };
            List<Control> held = HoldPages();
            step("pages held");
            ApplyStatus(Map(reply, "status"), null);
            step("status");
            if (nowLastCheck != null && Writes("overview")) SteadyFact(nowLastCheck, Ago(Number(Map(Map(reply, "status"), "watcher"), "last_tick_at")));
            step("the Overview's Last check, with the layout its new words ask for");
            if (pendingList != null && Writes("pending")) FillList(pendingList, WithDemo(Items(reply, "pending"), demoPending, false), true);
            if (historyList != null && Writes("history")) FillList(historyList, WithDemo(Items(reply, "history"), demoHistory, true), false);
            step("lists filled");
            if (recentGrid != null && Writes("overview")) FillRecent(Items(reply, "history"));
            step("recent filled");
            UpdateCountdowns();
            step("countdowns");
            SnapshotApplied(reply);
            step("edition's part");
            LayOutHeld(held);
            step("pages laid out");
            Mirror.HeldNow += 5;
            BeginInvoke((MethodInvoker)delegate { ApplySnapshot(reply); });
            RepeatDrain();
            step("all of it again, five seconds on");
            BeginInvoke((MethodInvoker)delegate { ApplySnapshot(reply); });
            RepeatDrain();
            step("all of it again, at the same moment (no word changes)");
        }

        /// "Last check" on the page in front written the window's way (SteadyFact) and as every other fact is, from the same
        /// words before: what differs in any control's place on the page, or in the page as drawn. Empty for nothing.
        internal List<string> RepeatFact(string page, double now)
        {
            var said = new List<string>();
            Label fact = page == "overview" ? nowLastCheck : diagLastCheck;
            Control sheet = fact;
            while (!(sheet is SoftPage)) sheet = sheet.Parent;
            string wide = "a check so long ago that it takes ";
            var words = new List<string>();
            foreach (double ago in new double[] { 0, 5, 59, 61, 3599, 3700, 86000, 90000, 864000, 0 }) words.Add(Ago(now - ago));
            words.Add(wide + wide + wide + wide + "more than one line");
            words.Add(wide + wide + wide + wide + wide + "more than one line");
            words.Add(Ago(now - 5));
            words.Add("");
            words.Add(Ago(now - 59));
            string before = fact.Text;
            foreach (string word in words)
            {
                fact.Text = before;
                SteadyFact(fact, word);
                string placed = RepeatPlaces(sheet);
                byte[] drawn = RepeatDrawn(sheet);
                fact.Text = before;
                fact.Text = word;
                if (RepeatPlaces(sheet) != placed) said.Add(page + ": placed otherwise from '" + before + "' to '" + word + "'");
                byte[] then = RepeatDrawn(sheet);
                int other = 0;
                for (int i = 0; i < then.Length; i++) if (then[i] != drawn[i]) other++;
                if (other > 0) said.Add(page + ": " + other + " bytes drawn otherwise from '" + before + "' to '" + word + "'");
                before = word;
            }
            return said;
        }

        private static string RepeatPlaces(Control at)
        {
            var text = new StringBuilder(at.Bounds.ToString()).Append(at.Margin);
            foreach (Control child in at.Controls) text.Append('[').Append(RepeatPlaces(child)).Append(']');
            return text.ToString();
        }

        private static byte[] RepeatDrawn(Control sheet)
        {
            using (var picture = new Bitmap(sheet.Width, sheet.Height))
            {
                sheet.DrawToBitmap(picture, new Rectangle(0, 0, sheet.Width, sheet.Height));
                var all = picture.LockBits(new Rectangle(0, 0, sheet.Width, sheet.Height), System.Drawing.Imaging.ImageLockMode.ReadOnly,
                                           System.Drawing.Imaging.PixelFormat.Format32bppArgb);
                var bytes = new byte[all.Stride * all.Height];
                System.Runtime.InteropServices.Marshal.Copy(all.Scan0, bytes, 0, bytes.Length);
                picture.UnlockBits(all);
                return bytes;
            }
        }

        internal bool RepeatMaking { get { return prepareQueued || buildQueued; } }

        /// The pages not yet shown being made ready, as a window just opened has them: waiting for the next idle turn.
        internal void RepeatPreparing()
        {
            PreparePagesLater();
            if (!prepareQueued) throw new InvalidOperationException("no page is being made ready");
        }

        internal static List<string> RepeatPagesThere()
        {
            var pages = new List<string>(PageOrder);
            RepeatEditionPages(pages);
            return pages;
        }

        /// The edition's own pages that are always there (RepeatAdvanced.cs, the advanced edition's).
        static partial void RepeatEditionPages(List<string> pages);
        partial void RepeatEditionShow(string name, ref bool shown);
        partial void RepeatEditionStill(ref bool still);
    }

    /// The Dashboard open on canned replies.
    internal abstract class RepeatDashboard : RepeatAction
    {
        internal override bool SampleHeaps { get { return true; } }

        protected readonly RepeatReplies Replies = new RepeatReplies();
        protected SettingsForm Form;
        private System.Threading.ThreadExceptionEventHandler caught;

        internal override void Start(Dictionary<string, object> task)
        {
            caught = (sender, e) => Log(e.Exception.ToString());
            Application.ThreadException += caught;
            began = Mirror.HeldNow = (double)task["now"];
            // As many threads as the pool starts with and no more: one more, made when reads wait for each other, is no growth
            // of the window's.
            int threads, ports;
            System.Threading.ThreadPool.GetMinThreads(out threads, out ports);
            System.Threading.ThreadPool.SetMaxThreads(threads, ports);
            base.Start(task);
        }

        /// The thread pool's threads, all there at every reading, and each with the message queue Windows gives a thread at its
        /// first user32 call (BeginInvoke's post): one USER object, two kernel handles and some 8 KB of the native heap, once a
        /// thread. The runtime ends a thread that had nothing to do for some seconds and makes another when there is work, so a
        /// reading with fewer of them than the next one looked like growth: 150 KB between two readings on a PC with 22
        /// processors, 28 KB in CI (run 50817931953; found on 2026-12-22 by the heap's blocks, counted one by one).
        internal override void Ready()
        {
            // Those that are at work stay so (one waits for a reply); as many as are free are held at once, so all of them are there.
            int threads, ports;
            System.Threading.ThreadPool.GetAvailableThreads(out threads, out ports);
            using (var all = new System.Threading.CountdownEvent(threads))
            using (var go = new System.Threading.ManualResetEventSlim(false))
            using (var gone = new System.Threading.CountdownEvent(threads))
            {
                for (int thread = 0; thread < threads; thread++)
                    System.Threading.ThreadPool.QueueUserWorkItem(delegate { PeekMessageW(new byte[64], IntPtr.Zero, 0, 0, 0); all.Signal(); go.Wait(); gone.Signal(); });
                all.Wait();
                go.Set();
                gone.Wait();
            }
        }

        [System.Runtime.InteropServices.DllImport("user32.dll")]
        private static extern bool PeekMessageW(byte[] message, IntPtr window, uint first, uint last, uint remove);

        private double began;
        /// How many repetitions the window's moment goes on for before it starts again: every countdown and age it writes
        /// has then been written before, so what is remembered by its words is full after the first turn.
        protected virtual int Turn { get { return 1; } }

        internal override void Repeat(int i)
        {
            if (i % Turn == 0) Mirror.HeldNow = began;
            Once(i);
        }

        internal override void Stop()
        {
            base.Stop();
            foreach (string one in Replies.Missing) Log("not answered: " + one);
            Application.ThreadException -= caught;
            PersistentBridge.Answers = null;
            Mirror.HeldNow = 0;
        }

        protected void Open(Dictionary<string, object> form)
        {
            SettingsForm.RepeatReady((string)form["theme"], (string)form["design"]);
            Replies.Adopt((List<object>)form["answers"]);
            Form = SettingsForm.RepeatOpen(Replies, Log);
        }

        /// Every page built and shown once: a window makes the rest ready while it is idle, which is no growth.
        protected void Visit(string last)
        {
            foreach (string page in SettingsForm.RepeatPagesThere())
            {
                Form.RepeatShow(page);
                Form.RepeatPump();
            }
            Form.RepeatShow(last);
            Form.RepeatPump();
        }

        protected Dictionary<string, object> FormAt(int i)
        {
            var forms = (List<object>)Task["forms"];
            return (Dictionary<string, object>)forms[i % forms.Count];
        }

        protected override void End()
        {
            if (Form != null) Form.Dispose();
            Form = null;
            Application.DoEvents();
        }

        internal override void Settle() { if (Form != null) Form.RepeatPump(); }

        /// Five seconds of the window's clock, the fifth of which reads the Dashboard again, and the answer applied.
        protected void FiveSeconds(bool reads = true)
        {
            int asked = Replies.Asked;
            for (int second = 0; second < 5; second++) Form.RepeatTick();
            Form.RepeatPump();
            if (reads && Replies.Asked == asked) throw new InvalidOperationException("nothing was read again");
        }
    }

    /// The five-second refresh on the page in front: the same answer again, another one each time, none in time, or one that
    /// comes after the next refresh was due.
    internal sealed class RepeatRefresh : RepeatDashboard
    {
        private readonly string kind;
        private readonly List<byte[]> given = new List<byte[]>();

        internal RepeatRefresh(string kind) { this.kind = kind; }

        protected override int Turn { get { return 6; } }

        protected override void Begin()
        {
            Open(FormAt(0));
            foreach (object line in (List<object>)Task["dashboards"]) given.Add(RepeatReplies.Bytes(line));
            Visit((string)Task["page"]);
        }

        // Bytes handed out over all refreshes measured step by step, and how many those were.
        private long ticksBytes, readBytes, parseBytes, applyBytes, drawBytes, drawn, measured, turns;
        private readonly Dictionary<string, long> apart = new Dictionary<string, long>();
        private Bitmap canvas;
        private readonly List<Control> invalidated = new List<Control>();

        private static long Handed() { return RepeatBytes.Now(); }

        private void Heard(object sender, InvalidateEventArgs e) { invalidated.Add((Control)sender); }
        private long texts;
        private void Worded(object sender, EventArgs e) { texts++; }

        private void Hook(Control control, bool on)
        {
            if (on)
            {
                control.Invalidated += Heard;
                control.TextChanged += Worded;
            }
            else
            {
                control.Invalidated -= Heard;
                control.TextChanged -= Worded;
            }
            foreach (Control child in control.Controls) Hook(child, on);
        }

        /// The steps of one refresh, each with the bytes it hands out: the four seconds that only count down, the reply's text
        /// read and parsed (on the thread pool, as the window's own), its snapshot applied with the layout that follows, and
        /// every control that asked to be drawn again drawn once into a bitmap held by the check (the window is on no screen,
        /// so Windows asks it to draw nothing; DrawToBitmap is near, not equal to, what a screen asks).
        private void Stepped()
        {
            long read = Replies.ReadBytes, parse = Replies.ParseBytes;
            long start = Handed();
            // Up to the second that reads: four of them, the window's clock being where five seconds ago it read.
            while (!Form.RepeatReadsNext) Form.RepeatTick();
            long ticked = Handed();
            invalidated.Clear();
            Hook(Form, true);
            try
            {
                int asked = Replies.Asked;
                Replies.Answered.Reset();
                Form.RepeatTick();
                // The reply handed back, and its snapshot posted to the window: then taken as the window's loop takes it.
                if (!Replies.Answered.WaitOne(10000)) throw new InvalidOperationException("nothing was read again");
                System.Threading.Thread.Sleep(20);
                turns += Form.RepeatDrain();
                if (Replies.Asked == asked) throw new InvalidOperationException("nothing was read again");
            }
            finally { Hook(Form, false); }
            long applied = Handed();
            if (canvas == null) canvas = new Bitmap(Math.Max(1, Form.Width), Math.Max(1, Form.Height));
            var draw = new List<Control>();
            foreach (Control control in invalidated)
            {
                if (draw.Contains(control) || !control.Visible || control.Width <= 0 || control.Height <= 0) continue;
                bool under = false;
                for (Control up = control.Parent; up != null && !under; up = up.Parent) under = invalidated.Contains(up);
                if (!under) draw.Add(control);
            }
            invalidated.Clear();
            long before = Handed();
            foreach (Control control in draw)
                control.DrawToBitmap(canvas, new Rectangle(0, 0, Math.Min(control.Width, canvas.Width), Math.Min(control.Height, canvas.Height)));
            drawBytes += Handed() - before;
            drawn += draw.Count;
            long readNow = Replies.ReadBytes - read, parseNow = Replies.ParseBytes - parse;
            ticksBytes += ticked - start;
            readBytes += readNow;
            parseBytes += parseNow;
            applyBytes += applied - ticked;
            measured++;
            Form.RepeatApart(apart);
        }

        internal override void Settle()
        {
            base.Settle();
            if (measured == 0) return;
            Extra["refreshes measured"] = (double)measured;
            Extra["bytes a refresh"] = new Dictionary<string, object>
            {
                { "four seconds counting down", (double)(ticksBytes / measured) },
                { "reply read", (double)(readBytes / measured) },
                { "reply parsed", (double)(parseBytes / measured) },
                { "snapshot applied and laid out", (double)(applyBytes / measured) },
                { "drawn again", (double)(drawBytes / measured) },
            };
            Extra["controls drawn again a refresh"] = (double)drawn / measured;
            Extra["loop turns a refresh"] = (double)turns / measured;
            Extra["texts changed a refresh"] = (double)texts / measured;
            var parts = new Dictionary<string, object>();
            foreach (KeyValuePair<string, long> part in apart) parts[part.Key] = (double)(part.Value / measured);
            Extra["applied, part by part"] = parts;
            Extra["reply bytes"] = (double)(Replies.Next ?? given[0]).Length;
        }

        protected override void End()
        {
            if (canvas != null) canvas.Dispose();
            canvas = null;
            base.End();
        }

        internal override void Once(int i)
        {
            if (kind == "changed") Replies.Next = given[i % given.Count];
            if (kind == "unchanged" || kind == "changed")
            {
                Stepped();
                Did("refresh");
                return;
            }
            if (kind == "failed")
            {
                Replies.Fail = true;
                FiveSeconds();
                Replies.Fail = false;
                Did("failed");
            }
            if (kind == "late")
            {
                using (var hold = new System.Threading.ManualResetEvent(false))
                {
                    Replies.Hold = hold;
                    for (int second = 0; second < 10; second++) Form.RepeatTick();
                    if (!Form.RepeatRefreshing) throw new InvalidOperationException("the answer was not late");
                    hold.Set();
                    Form.RepeatPump();
                    Replies.Hold = null;
                }
                Did("late");
            }
            FiveSeconds();
            Did("refresh");
        }
    }

    /// Every page shown in turn, from the first to the last and to the first again, five seconds on each (the settings page
    /// reads no Dashboard).
    internal sealed class RepeatPages : RepeatDashboard
    {
        protected override void Begin()
        {
            Open(FormAt(0));
            Visit("overview");
        }

        internal override void Once(int i)
        {
            foreach (string page in (List<string>)Pages())
            {
                Form.RepeatFresh();
                Form.RepeatShow(page);
                Form.RepeatPump();
                FiveSeconds(page != "settings");
                Did("page " + page);
            }
        }

        private static List<string> Pages()
        {
            List<string> pages = SettingsForm.RepeatPagesThere();
            pages.Add(pages[0]);
            return pages;
        }
    }

    /// "Last check" written the short way and the long one, on both pages that say it, in each form: nothing may differ.
    internal sealed class RepeatFacts : RepeatDashboard
    {
        internal override void Once(int i)
        {
            // Once is enough: nothing here is about what a repetition keeps.
            if (Extra.ContainsKey("differs")) return;
            var differs = new List<object>();
            for (int form = 0; form < ((List<object>)Task["forms"]).Count; form++)
            {
                Open(FormAt(form));
                foreach (string page in new[] { "overview", "diagnostics" })
                {
                    Form.RepeatShow(page);
                    Form.RepeatPump();
                    foreach (string one in Form.RepeatFact(page, (double)Task["now"])) differs.Add(form + " " + one);
                    Did("facts " + form + " " + page);
                }
                End();
            }
            Extra["differs"] = differs;
        }
    }

    /// A window closed before its pages were all made ready, no idle turn coming after: what the application still calls.
    internal sealed class RepeatClosed : RepeatDashboard
    {
        internal override void Once(int i)
        {
            if (Extra.ContainsKey("left")) return;
            Open(FormAt(0));
            // Whatever the opening left queued is done first, so what is counted is this. What stays is the process's own (one
            // filter for every window's focus rings).
            var waited = System.Diagnostics.Stopwatch.StartNew();
            while (Form.RepeatMaking)
            {
                if (waited.ElapsedMilliseconds > 120000) throw new InvalidOperationException("the pages were not made ready");
                Application.DoEvents();
                Application.RaiseIdle(EventArgs.Empty);
                System.Threading.Thread.Sleep(1);
            }
            int before = Held();
            Form.RepeatPreparing();
            int during = Held();
            End();
            Extra["before"] = (double)before;
            Extra["during"] = (double)during;
            Extra["left"] = (double)Held();
            Did("closed");
        }

        // The window's idle handlers and the messages it listens to, of all the application has.
        private static int Held()
        {
            const BindingFlags any = BindingFlags.Static | BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public;
            Type contexts = typeof(Application).GetNestedType("ThreadContext", BindingFlags.NonPublic);
            object context = contexts.GetMethod("FromCurrent", any).Invoke(null, null);
            var idle = (Delegate)contexts.GetField("idleHandler", any).GetValue(context);
            var filters = (System.Collections.ArrayList)contexts.GetField("messageFilters", any).GetValue(context);
            return (idle == null ? 0 : idle.GetInvocationList().Length) + (filters == null ? 0 : filters.Count);
        }
    }

    /// The whole window opened and closed, each time in the next language, theme and design. A window whose language or theme
    /// changes opens again as a new process (Reopen), so what one leaves in this process is left in none of a person's; this
    /// is what the window's own statics keep of a window that is gone.
    internal sealed class RepeatOpened : RepeatDashboard
    {
        // Both native counters are known growth. Count kept windows only at the original stretch boundaries.
        internal override bool SampleHeaps { get { return false; } }

        // The check's own records, static so that the walk, which follows the action's fields, does not count them.
        private static readonly List<WeakReference> gone = new List<WeakReference>();
        private static readonly List<object> kept = new List<object>();

        internal override void Once(int i)
        {
            RepeatGraph.Sought.Clear();
            Open(FormAt(i));
            gone.Add(new WeakReference(Form));
            End();
            Did("opened");
        }

        internal override void Settle()
        {
            GC.Collect();
            GC.WaitForPendingFinalizers();
            GC.Collect();
            int alive = 0;
            RepeatGraph.Sought.Clear();
            foreach (WeakReference one in gone)
            {
                object form = one.Target;
                if (form == null) continue;
                alive++;
                RepeatGraph.Sought.Add(form);
                // A Windows Forms timer left running holds itself, and what its Tick reaches, from a handle of its own.
                for (Type type = form.GetType(); type != typeof(Form); type = type.BaseType)
                    foreach (FieldInfo field in type.GetFields(BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.DeclaredOnly))
                    {
                        var timer = field.GetValue(form) as Timer;
                        if (timer != null && timer.Enabled) Log("a closed window's timer still runs: " + field.Name);
                    }
            }
            // One a reading: after N, 2N and 4N.
            kept.Add((double)alive);
        }

        protected override void End()
        {
            base.End();
            RepeatGraph.Sought.Clear();
        }

        internal override void Stop()
        {
            Extra["windows kept"] = kept;
            base.Stop();
        }
    }
}
