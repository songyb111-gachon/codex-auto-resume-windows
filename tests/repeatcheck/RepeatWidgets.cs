// The fast check's actions on what moves and what is asked in the window (RepeatWindow.cs; stage 5): every control with a timer
// of its own that is no window of its own, begun and waited for to its end by Windows' real timers; and every background
// question the window asks beside its refresh, with the dialogs that ask one, each built and closed and never shown.
// The window is the offscreen one of RepeatWindow.cs; here alone it is told that Windows animates.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Reflection;
using System.Windows.Forms;

namespace CodexAutoResume
{
    internal sealed partial class SettingsForm
    {
        /// Each question the window asks off its own thread, by name, asked once.
        internal Dictionary<string, Action> RepeatQuestions()
        {
            return new Dictionary<string, Action>(StringComparer.Ordinal)
            {
                { "failure seen", delegate { acknowledged = false; AcknowledgeFailure(); } },
                { "failure read", RefreshFailure },
                { "called", delegate { CallAsync("power-action", null, delegate { }); } },
                { "preview", SchedulePreview },
                { "power off seen", delegate { CallAsync("home-suggestion", null, delegate { }, true); } },
            };
        }

        /// Each dialog that has a timer or a worker of its own, built as its button builds it. Never shown.
        /// The row the row dialogs are built for: the first pending one seen, kept, as a reply without any comes in a mixture too.
        private Dictionary<string, object> repeatRow;

        internal Dictionary<string, Func<Form>> RepeatDialogs()
        {
            List<object> pending = Items(snapshot, "pending");
            if (repeatRow == null && pending.Count > 0) repeatRow = (Dictionary<string, object>)pending[0];
            if (repeatRow == null) throw new InvalidOperationException("no pending row for the row dialogs");
            var row = repeatRow;
            return new Dictionary<string, Func<Form>>(StringComparer.Ordinal)
            {
                { "conversation message", () => BuildConversationMessage(row, "go on") },
                { "once words", () => BuildOnceWords(row, "only this once") },
                { "logs", BuildLogs },
                { "detection check", BuildDetectionCheck },
            };
        }

        internal bool RepeatPreviewing { get { return previewTimer != null && previewTimer.Enabled; } }
    }

    /// Waiting for a timer of Windows' own, and seeing it tick.
    internal abstract class RepeatTimed : RepeatDashboard
    {
        private const BindingFlags Any = BindingFlags.Instance | BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public;
        private static readonly MethodInfo Raise = typeof(Timer).GetMethod("OnTick", BindingFlags.Instance | BindingFlags.NonPublic);

        /// Messages until `done`. How long that takes is the machine's: at 100 % this process, below the others, has few turns a
        /// second, and a timer's message comes only to a thread with nothing else to do. So the limit is what this thread was
        /// given - 3000 turns and ten seconds, several times the longest animation - and a machine that gives fewer in ten
        /// minutes is said to be too busy, which is no growth and no fault of the control.
        protected void Until(string what, Func<bool> done)
        {
            var waited = System.Diagnostics.Stopwatch.StartNew();
            for (int turns = 0; !done(); turns++)
            {
                if (turns > 3000 && waited.ElapsedMilliseconds > 10000)
                    throw new InvalidOperationException(what + " did not end in " + turns + " turns and " + waited.ElapsedMilliseconds / 1000 + " s");
                if (waited.ElapsedMilliseconds > 600000)
                    throw new InvalidOperationException("the machine was too busy: " + turns + " turns in ten minutes while waiting for " + what);
                Application.DoEvents();
                System.Threading.Thread.Sleep(1);
            }
        }

        /// `begin`, then messages until the timer in `widget`'s `field` has ticked and `done` says so.
        protected void Ticks(string name, Type type, object widget, string field, Action begin, Func<bool> done)
        {
            begin();
            var timer = (Timer)type.GetField(field, Any).GetValue(widget);
            if (timer == null) throw new InvalidOperationException(name + " made no timer");
            int ticks = 0;
            EventHandler heard = delegate { ticks++; };
            timer.Tick += heard;
            Until(name, () => ticks > 0 && done());
            timer.Tick -= heard;
            Did(name);
        }

        /// One tick of a timer a person's slow press would wait for.
        protected static void TickNow(Type type, object widget, string field) { Raised((Timer)type.GetField(field, Any).GetValue(widget)); }

        protected static void Raised(Timer timer) { Raise.Invoke(timer, new object[] { EventArgs.Empty }); }

        protected static object Held(Type type, object widget, string field) { return type.GetField(field, Any).GetValue(widget); }
    }

    /// Each moving control made, moved to its end and closed.
    internal sealed class RepeatWidgets : RepeatTimed
    {
        private Panel ground;

        protected override void Begin()
        {
            Open(FormAt(0));
            Visit("overview");
            Soft.WindowsAnimates = delegate { return true; };
            ground = new Panel { Bounds = new Rectangle(0, 0, 400, 300) };
            Form.Controls.Add(ground);
            ground.BringToFront();
            Form.RepeatPump();
        }

        private T Put<T>(T control, int width, int height) where T : Control
        {
            control.Bounds = new Rectangle(10, 10, width, height);
            ground.Controls.Add(control);
            control.CreateControl();
            if (!Motion.Allowed(control)) throw new InvalidOperationException(control.GetType().Name + " may not move here");
            return control;
        }

        internal override void Once(int i)
        {
            using (var owner = Put(new Label(), 80, 20))
            using (var glide = new Transition(owner, 0.0))
                Ticks("Transition", typeof(Transition), glide, "timer", () => glide.To(1.0, true), () => !glide.Running);
            using (var said = Put(new AsideLabel { Text = "its own" }, 120, 20))
            {
                Ticks("AsideLabel", typeof(AsideLabel), said, "timer", () => said.Arrive(5), () => !said.Arriving && !said.Fading);
                Ticks("AsideLabel aside", typeof(AsideLabel), said, "timer", () => said.Aside("an aside", 5, 5),
                      () => !said.Saying && !said.Fading && said.Text == "its own");
            }
            using (var light = Put(new HaloDot(), 40, 40))
                Ticks("HaloDot", typeof(HaloDot), light, "timer", () => { light.State = "monitoring"; light.Sweep(); Beats(light); }, () => true);
            using (var scene = new SoftDayScene())
            {
                ground.Controls.Add(scene);
                Ticks("SoftDayScene", typeof(SoftDayScene), scene, "timer", () => scene.Place(true, "christmas", 0, 0, 200, 60, 1.0, 16), () => true);
                scene.Place(false, null, 0, 0, 0, 0, 1.0, 0);
                if (scene.Moving) throw new InvalidOperationException("a scene put away still moves");
            }
            using (var pill = Put(new Label(), 60, 20))
            using (var hint = new PillHint(pill))
            {
                Ticks("PillHint", typeof(PillHint), hint, "timer", () => hint.Follow("christmas"), () => true);
                hint.Follow(null);
            }
            bool lapsed = false;
            Ticks("BusyHold", typeof(BusyHold), null, "timer", () => BusyHold.Begin(() => lapsed = true), () => lapsed && !BusyHold.On);
            using (var owner = Put(new Label(), 80, 20))
            using (var wait = new SkeletonWait(owner))
            {
                Ticks("SkeletonWait", typeof(SkeletonWait), wait, "delay", wait.Begin, () => wait.OnScreen);
                Ticks("Skeleton", typeof(Skeleton), null, "timer", () => { Skeleton.Kick(); wait.End(); }, () => !wait.OnScreen);
            }
            Until("Skeleton", () => { Skeleton.Kick(); Application.DoEvents(); Skeleton.Tick(); return !Skeleton.Running; });
            Paged();
            Revealed();
        }

        // A light that is not in the header runs its loop only where its own rule says so: its timer, begun as its state's is.
        private static void Beats(HaloDot light) { ((Timer)Held(typeof(HaloDot), light, "timer")).Start(); }

        private void Paged()
        {
            using (var page = Put(new SoftPage { Scrolls = true }, 200, 100))
            {
                page.Controls.Add(new Label { Bounds = new Rectangle(0, 0, 100, 900) });
                page.PerformLayout();
                if (!page.Overflowing) throw new InvalidOperationException("the page has nothing to scroll");
                Ticks("SoftPage", typeof(SoftPage), page, "glide", () => page.ScrollTo(200, true), () => !page.Gliding);
                page.ScrollTo(0, false);
                // The track pressed near its end and held: Windows' own delay before it repeats is not waited for.
                Rectangle track = page.Bar.Track;
                var press = new MouseEventArgs(MouseButtons.Left, 1, track.X + track.Width / 2, track.Bottom - 2, 0);
                typeof(SoftScrollBar).GetMethod("OnMouseDown", BindingFlags.Instance | BindingFlags.NonPublic).Invoke(page.Bar, new object[] { page, press });
                TickNow(typeof(SoftScrollBar), page.Bar, "repeat");
                Ticks("SoftScrollBar", typeof(SoftScrollBar), page.Bar, "repeat", () => { }, () => true);
                typeof(SoftScrollBar).GetMethod("OnMouseUp", BindingFlags.Instance | BindingFlags.NonPublic).Invoke(page.Bar, new object[] { page, press });
                page.Capture = false;
            }
        }

        private void Revealed()
        {
            using (var part = Put(new Label { Text = "a part" }, 120, 40))
            {
                if (!SoftReveal.Entered(part)) throw new InvalidOperationException("the part did not fade in");
                SoftReveal cover = null;
                foreach (Control each in Form.Controls) if (each is SoftReveal) cover = (SoftReveal)each;
                Ticks("SoftReveal", typeof(SoftReveal), cover, "timer", () => { }, () => SoftReveal.Live == 0);
            }
        }

        protected override void End()
        {
            base.End();
            Soft.WindowsAnimates = delegate { return false; };
        }
    }

    /// Each question the window asks off its own thread, and each dialog that has one, built and closed.
    internal sealed class RepeatQuestions : RepeatTimed
    {
        protected override void Begin()
        {
            Open(FormAt(0));
            Visit("settings");
        }

        internal override void Once(int i)
        {
            foreach (KeyValuePair<string, Action> question in Form.RepeatQuestions())
            {
                question.Value();
                Until(question.Key, () => !Form.RepeatPreviewing);
                Form.RepeatPump();
                Did(question.Key);
            }
            foreach (KeyValuePair<string, Func<Form>> dialog in Form.RepeatDialogs())
            {
                using (dialog.Value()) Did(dialog.Key);
                Form.RepeatPump();
            }
        }
    }

    /// Everything the open window is taken through here - its pages, its refreshes as they come, fail or come late, its questions
    /// and its dialogs - in another order each time, in one window.
    internal sealed class RepeatWindowMixed : RepeatTimed
    {
        private readonly RepeatOrder order = new RepeatOrder();
        private readonly List<KeyValuePair<string, Action>> every = new List<KeyValuePair<string, Action>>();
        private readonly List<byte[]> given = new List<byte[]>();
        private int replies;

        protected override int Turn { get { return 6; } }

        protected override void Begin()
        {
            Extra["seed"] = (double)order.Seed;
            Open(FormAt(0));
            Visit("overview");
            foreach (object line in (List<object>)Task["dashboards"]) given.Add(RepeatReplies.Bytes(line));
            foreach (string page in SettingsForm.RepeatPagesThere())
            {
                string shown = page;
                Add("page " + page, () => { Form.RepeatFresh(); Form.RepeatShow(shown); Form.RepeatPump(); Refreshed(); });
            }
            Add("changed", () => { Replies.Next = given[replies++ % given.Count]; Refreshed(); });
            Add("failed", () => { Replies.Fail = true; Refreshed(); Replies.Fail = false; Refreshed(); });
            Add("late", Late);
            foreach (KeyValuePair<string, Action> question in Form.RepeatQuestions())
            {
                KeyValuePair<string, Action> asked = question;
                Add(asked.Key, () => { asked.Value(); Until(asked.Key, () => !Form.RepeatPreviewing); Form.RepeatPump(); });
            }
            foreach (string dialog in Form.RepeatDialogs().Keys)
            {
                string named = dialog;
                Add(named, () => { using (Form.RepeatDialogs()[named]()) { } });
            }
        }

        private void Add(string name, Action act) { every.Add(new KeyValuePair<string, Action>(name, act)); }

        // The settings page reads no Dashboard.
        private void Refreshed() { FiveSeconds(Form.RepeatPage != "settings"); }

        private void Late()
        {
            if (Form.RepeatPage == "settings") return;
            using (var hold = new System.Threading.ManualResetEvent(false))
            {
                Replies.Hold = hold;
                for (int second = 0; second < 10; second++) Form.RepeatTick();
                hold.Set();
                Form.RepeatPump();
                Replies.Hold = null;
            }
        }

        internal override void Once(int i)
        {
            foreach (int at in order.Of(every.Count))
            {
                every[at].Value();
                Did(every[at].Key);
            }
        }

        // Each reading is taken where the last one was: every page given one reply, as a page keeps what it was last given
        // (History's list the rows of the reply it last showed), then the overview.
        internal override void Settle()
        {
            if (Form == null) return;
            foreach (string page in SettingsForm.RepeatPagesThere())
            {
                if (page == "settings") continue;
                Replies.Next = given[0];
                Form.RepeatShow(page);
                Form.RepeatPump();
                FiveSeconds();
            }
            Replies.Next = given[0];
            Form.RepeatShow("overview");
            Form.RepeatPump();
            FiveSeconds();
            base.Settle();
            // The caches that let everything go at a size of their own (repeatwindow.py BOUNDED) are let go here: what they
            // filled with meanwhile is no growth, and would be read as one, or hide one.
            Emptied(typeof(WrapLabel), "remembered");
            Emptied(typeof(Soft), "measured");
            Emptied(typeof(Soft), "wrapped");
        }

        private static void Emptied(Type type, string name)
        {
            ((System.Collections.IDictionary)type.GetField(name, System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.NonPublic).GetValue(null)).Clear();
        }
    }
}
