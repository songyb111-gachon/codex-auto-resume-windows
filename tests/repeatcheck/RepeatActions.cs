// The fast check's actions on the host's side (tests/repeatcheck/RepeatCheck.cs): each surface driven as Windows and the pump drive it, by the
// messages its own window procedure takes and the clocks it reads. Nothing is shown: every call that would reach the screen
// goes through src/gui/SurfaceScreen.cs, whose Probe is set (the windows are made and never shown), the icon's shell calls are
// records, and the clocks are the surfaces' own fields.
//
// `Once(i)` is one repetition, the i-th variant (language, theme, design, day, size, what it says) of a list the Python
// hands over, so a whole turn of the list is the same work each time. N is a whole number of turns: what is remembered by
// its look is full after the first, and the counts at N, 2N and 4N say so (a cache still filling at 2N would be named as
// rising). A new action is a class here, a name in Make, and a line in repeatcheck.py's ACTIONS.
using System;
using System.Collections.Generic;
using System.Reflection;

namespace CodexAutoResume
{
    /// What RepeatCheck.cs asks of the sources it is compiled with: here the host's.
    internal static class RepeatSide
    {
        internal static Dictionary<string, object> Read(string text) { return (Dictionary<string, object>)Json.ParseDocument(text); }
        internal static int? Elsewhere(string[] args) { return null; }
        internal static long GdipObjects { get { return SurfaceGdip.GdipObjects; } }
        internal static IEnumerable<KeyValuePair<string, object>> Inside(object value) { yield break; }
        internal static IEnumerable<KeyValuePair<string, object>> Roots() { yield break; }

        internal static RepeatAction Make(string name)
        {
            switch (name)
            {
                case "frames": return new RepeatFrames();
                case "icon": return new RepeatIcon();
                case "tip": return new RepeatTip();
                case "popup": return new RepeatPopup();
                case "menu": return new RepeatMenu();
                case "card": return new RepeatCard();
                case "stack": return new RepeatStack();
                case "look": return new RepeatLook();
                case "refused": return new RepeatRefused();
                case "asked": return new RepeatAsked();
                case "mixed": return new RepeatMixed();
            }
            throw new ArgumentException("no action " + name);
        }
    }

    /// An action of the host's surfaces.
    internal abstract class RepeatSurface : RepeatAction
    {
        protected List<object> Variants;
        private const double Began = 1000.0;
        protected double Clock = Began;
        protected double Today = 1800000000.0;
        private List<string> record;

        /// Whether the screen's calls are records (false: the icon's real frames, which need no window).
        protected virtual bool Probed { get { return true; } }

        internal override void Start(Dictionary<string, object> task)
        {
            Variants = (List<object>)task["variants"];
            record = Probed ? new List<string>() : null;
            SurfaceScreen.Probe = record;
            base.Start(task);
        }

        internal override void Stop()
        {
            try
            {
                base.Stop();
            }
            finally
            {
                SurfaceScreen.Probe = null;
                SurfaceScreen.Posted.Clear();
                SurfaceScreen.Styles.Clear();
            }
        }

        /// One repetition. Each turn of the variants starts the surfaces' clock again, so a light or a day's scene is at the same
        /// moment in every turn, and a reading never differs from another by where a twinkle was.
        internal override void Repeat(int i)
        {
            if (i % Variants.Count == 0) Clock = Began;
            Once(i);
        }

        /// Between two repetitions: the probe's own record counted and emptied, so it is no growth of the surfaces'.
        internal override void Between()
        {
            if (record == null) return;
            foreach (string line in record)
            {
                int space = line.IndexOf(' ');
                string call = space < 0 ? line : line.Substring(0, space);
                int count;
                Calls.TryGetValue(call, out count);
                Calls[call] = count + 1;
            }
            record.Clear();
            SurfaceScreen.Posted.Clear();
            SurfaceScreen.Styles.Clear();
        }

        // ------------------------------------------------------------------ one variant
        protected Dictionary<string, object> At(int i) { return (Dictionary<string, object>)Variants[i % Variants.Count]; }
        protected static string Text(Dictionary<string, object> map, string key) { return SurfaceRender.Field(map, key) as string; }
        protected static bool Is(Dictionary<string, object> map, string key) { return Equals(SurfaceRender.Field(map, key), true); }
        protected static Dictionary<string, object> Map(Dictionary<string, object> map, string key)
        {
            return (Dictionary<string, object>)SurfaceRender.Field(map, key);
        }
        protected static uint Dpi(Dictionary<string, object> variant) { return (uint)(double)variant["dpi"]; }

        /// The stored look, as the `settings` event hands it over, and the variant's date.
        protected void Look(Dictionary<string, object> variant)
        {
            SurfaceTheme.AdoptSettings(new Dictionary<string, object> {
                { "theme", variant["theme"] }, { "design", variant["design"] }, { "reduce_motion", Is(variant, "reduced") } });
            Today = (double)variant["now"];
        }

        /// What draws a card: CardStack.Look's answers, with the day.
        protected static Dictionary<string, object> Drawn(Dictionary<string, object> variant)
        {
            var drawn = new Dictionary<string, object> {
                { "theme", variant["theme"] }, { "design", variant["design"] }, { "contrast", Is(variant, "contrast") },
                { "reduced", Is(variant, "reduced") || Is(variant, "contrast") }, { "text", variant["text"] } };
            if (Text(variant, "day") != null) drawn["day"] = variant["day"];
            return drawn;
        }

        protected static readonly int[] RepeatWork = { 0, 0, 3840, 2112 }, RepeatMonitor = { 0, 0, 3840, 2160 },
                                        RepeatIconBox = { 3300, 2112, 3340, 2160 };

        protected static long Point(int x, int y) { return (y & 0xFFFF) * 65536L + (x & 0xFFFF); }

        protected static int[] Middle(int[] rect) { return new[] { (rect[0] + rect[2]) / 2, (rect[1] + rect[3]) / 2 }; }
    }

    /// The icon's frames as its frame timer makes them: real icons (CreateIconIndirect, destroyed as they are replaced), in
    /// every state, over each day's look at a small and a large icon. The icon itself is never created.
    internal sealed class RepeatFrames : RepeatSurface
    {
        // Each state through one whole watching loop (five breaths of 4.4 s): every position and level it has.
        private const double StateMs = 22000;
        private TrayIcon tray;
        private readonly List<IconFrames> looks = new List<IconFrames>();
        private Func<double, List<IntPtr>, bool> frameFor;
        private Action<IntPtr> destroy;
        private readonly List<IntPtr> replaced = new List<IntPtr>();

        protected override bool Probed { get { return false; } }

        protected override void Begin()
        {
            tray = new TrayIcon { Log = Log, MotionAllowed = true, Epoch = 0.0 };
            frameFor = (Func<double, List<IntPtr>, bool>)Delegate.CreateDelegate(typeof(Func<double, List<IntPtr>, bool>), tray, "FrameFor");
            destroy = (Action<IntPtr>)Delegate.CreateDelegate(typeof(Action<IntPtr>), tray, "DestroyIcon");
            foreach (object look in (List<object>)Task["looks"])
                looks.Add(new IconFrames(look == null ? 20 : 24, TrayMotion.TrayFine, look as string));
        }

        internal override void Once(int i)
        {
            tray.Frames = looks[i % looks.Count];
            foreach (string state in TrayMotion.IconStates)
            {
                tray.IconState = state;
                double ms = 0;
                while (ms < StateMs)
                {
                    replaced.Clear();
                    if (frameFor(ms / 1000.0, replaced)) Did("frame");
                    foreach (IntPtr handle in replaced) if (handle != IntPtr.Zero) destroy(handle);
                    ms += TrayMotion.FrameMs(state, ms, false, tray.Frames.Fine) ?? 1000.0;
                }
            }
            if (tray.Frames == null) throw new InvalidOperationException("the icon gave its motion up");
        }

        protected override void End()
        {
            FieldInfo last = typeof(TrayIcon).GetField("frameIcon", BindingFlags.Instance | BindingFlags.NonPublic);
            var handle = (IntPtr)last.GetValue(tray);
            if (handle != IntPtr.Zero) destroy(handle);
        }
    }

    /// The whole icon by its messages: a snapshot, the one-second tick, its frames, the session locked and unlocked, the words
    /// changed, the day turning over (the frame table built again), the shell that says no hover word (its probe timer), and
    /// its menu opened with each entry chosen in turn. The menu and the popup it opens are stand-ins: theirs are actions of
    /// their own, and the icon's half is what is done with the choice.
    internal sealed class RepeatIcon : RepeatSurface
    {
        private TrayIcon tray;

        protected override void Begin()
        {
            tray = new TrayIcon
            {
                Log = Log, Days = true, Worker = work => work(), Monotonic = () => Clock, Now = () => Today, PerfCounter = () => 0.0,
                IconPath = (string)Task["icon"], Epoch = Clock, Actions = new RepeatPosts(),
                IconRectReader = () => RepeatIconBox, Cursor = () => new[] { 10, 10 }, AskContrast = () => false,
                AskReduced = () => false, AskBatterySaver = () => false, AskPlacement = () => false, AskOverflowOpen = () => false,
                Metric = index => 20, Pending = true, PowerArmed = () => "sleep", AskAppsLight = () => true,
                PreferAppModeCall = mode => true, MakeMenu = () => new RepeatChooser { Did = Did }, MakePopup = () => new RepeatOpened { Did = Did },
            };
            Look(At(0));
            tray.Create();
            Deliver();
        }

        private void Deliver()
        {
            while (SurfaceScreen.Posted.Count > 0)
            {
                long[] next = SurfaceScreen.Posted[0];
                SurfaceScreen.Posted.RemoveAt(0);
                tray.Message(new IntPtr(next[0]), (int)next[1], next[2], next[3]);
            }
        }

        internal override void Once(int i)
        {
            Dictionary<string, object> variant = At(i);
            Look(variant);
            tray.SetStrings(Map(variant, "strings"), Text(variant, "locale"), null);
            foreach (object one in (List<object>)Task["snapshots"])
            {
                tray.Update((Dictionary<string, object>)one);
                for (int second = 0; second < 3; second++)
                {
                    tray.Message(tray.Hwnd, TrayIcon.WM_TIMER, TrayIcon.TIMER_TICK, 0);
                    Deliver();
                    for (int frame = 0; frame < 6; frame++)
                    {
                        Clock += 0.156;
                        tray.Message(tray.Hwnd, TrayIcon.WM_TIMER, TrayIcon.TIMER_FRAME, 0);
                    }
                }
            }
            tray.Message(tray.Hwnd, TrayIcon.CALLBACK, 0, SurfaceNative.WM_MOUSEMOVE);
            Clock += TrayIcon.TipProbeS;
            tray.Message(tray.Hwnd, TrayIcon.WM_TIMER, TrayIcon.TIMER_TIP, 0);
            tray.Message(tray.Hwnd, TrayIcon.CALLBACK, 0, SurfaceNative.WM_CONTEXTMENU);
            tray.Message(tray.Hwnd, TrayIcon.WM_WTSSESSION_CHANGE, TrayIcon.WTS_SESSION_LOCK, 0);
            tray.Message(tray.Hwnd, TrayIcon.WM_WTSSESSION_CHANGE, TrayIcon.WTS_SESSION_UNLOCK, 0);
            if (tray.Frames == null || tray.FramesBroken) throw new InvalidOperationException("the icon has no frames");
        }

        protected override void End()
        {
            tray.Dispose();
            tray.Unregister();
        }
    }

    /// The icon's menu as a person who tries every entry: each enabled one chosen, by its id.
    internal sealed class RepeatChooser : ITrayMenu
    {
        internal Action<string> Did;
        public bool Visible { get { return false; } }
        public bool Open(List<object> items, Dictionary<string, object> strings, string locale, string letters, Action<object> chosen)
        {
            foreach (object entry in items)
            {
                var item = entry as Dictionary<string, object>;
                if (item == null) continue;
                Did("menu entry " + item["id"]);
                if ((bool)item["enabled"]) chosen(item["id"]);
            }
            return true;
        }
        public void Destroy() { }
    }

    /// The popup the icon's menu opens.
    internal sealed class RepeatOpened : ITrayPopup
    {
        internal Action<string> Did;
        public bool Visible { get { return false; } }
        public bool Attention() { return false; }
        public void OnSelect(bool keyboard) { }
        public void OnDoubleClick() { }
        public void Show() { Did("popup opened"); }
        public void Hide() { }
        public void Destroy() { }
        public void SetStrings(Dictionary<string, object> strings, string locale, string letters) { }
        public void Snapshot(Dictionary<string, object> popup) { }
        public void FollowSettings(Dictionary<string, object> values) { }
    }

    /// The core's answer to every action posted.
    internal sealed class RepeatPosts : IHostActions
    {
        public string Post(string action, IDictionary<string, object> fields) { return "{\"ok\": true}"; }
    }

    /// The icon's tooltip card: shown and faded in, its light's frames, its one-second ticks, the pointer gone, faded out.
    internal sealed class RepeatTip : RepeatSurface
    {
        private TipCard tip;
        private Dictionary<string, object> variant, snapshot;
        private int[] pointer;

        protected override void Begin()
        {
            tip = new TipCard(Say, () => false, Log, true)
            {
                Monotonic = () => Clock, Now = () => Today, Pointer = () => pointer,
                ScreenReader = (icon, point) => new TipCard.TipScreen { Box = RepeatIconBox, Dpi = Dpi(variant), Work = RepeatWork,
                                                                        Monitor = RepeatMonitor },
                AskContrast = () => Is(variant, "contrast"), AskReduced = () => Is(variant, "reduced"), AskAppsLight = () => true,
                AskTextScale = () => (double)variant["text"],
            };
        }

        private TipCard.Content Say()
        {
            Dictionary<string, object> strings = Map(variant, "strings");
            return new TipCard.Content { Parts = TrayWords.TooltipParts(snapshot, strings, Today, Text(variant, "edition")),
                                         Snapshot = snapshot, Strings = strings, Locale = Text(variant, "locale"), Letters = null };
        }

        /// To the card's own window, hidden, on this thread: Windows calls its procedure at once (it has no door of its own).
        [System.Runtime.InteropServices.DllImport("user32.dll")]
        private static extern IntPtr SendMessageW(IntPtr hwnd, uint message, IntPtr wParam, IntPtr lParam);

        private void Timer(int id) { SendMessageW(tip.Hwnd, SurfaceNative.WM_TIMER, new IntPtr(id), IntPtr.Zero); }

        internal override void Once(int i)
        {
            variant = At(i);
            var snapshots = (List<object>)Task["snapshots"];
            snapshot = (Dictionary<string, object>)snapshots[i % snapshots.Count];
            Look(variant);
            pointer = Middle(RepeatIconBox);
            tip.Show();
            for (int frame = 0; frame < 30; frame++)
            {
                Clock += 0.033;
                if (tip.Fade != null) Timer(TipCard.TipFade);
                Timer(TipCard.TipFrame);
                if (frame % 8 == 7) Timer(TipCard.TipWatch);
            }
            Today += 1;
            Timer(TipCard.TipTick);
            snapshot = (Dictionary<string, object>)snapshots[(i + 1) % snapshots.Count];
            Timer(TipCard.TipTick);
            pointer = new[] { 10, 10 };
            for (int look = 0; look < 20 && tip.Visible; look++)
            {
                Clock += 0.25;
                Timer(TipCard.TipWatch);
            }
            if (tip.Visible) throw new InvalidOperationException("the tip card stays");
            for (int frame = 0; frame < 20 && tip.Fade != null; frame++)
            {
                Clock += 0.033;
                Timer(TipCard.TipFade);
            }
        }

        protected override void End() { tip.Dispose(); }
    }

    /// The popup: opened, its opening, its light's and its day's frames, the pointer over every target, a switch pressed and
    /// answered, a tick, a new view while it is open, a row's own menu opened and left, the Tab key, and closed.
    internal sealed class RepeatPopup : RepeatSurface
    {
        private PopupWindow popup;
        private Dictionary<string, object> variant;

        protected override void Begin()
        {
            variant = At(0);
            popup = Made(Log, () => Clock, () => Today, () => variant);
        }

        internal static PopupWindow Made(Action<string> log, Func<double> clock, Func<double> today, Func<Dictionary<string, object>> variant)
        {
            return new PopupWindow(Map(variant(), "strings"), Text(variant(), "locale"), null, true, () => false)
            {
                Log = log, Monotonic = clock, Now = today, Actions = new RepeatPosts(), Worker = work => work(),
                ScreenReader = window => new PopupWindow.PopupScreen { Icon = RepeatIconBox, Cursor = new[] { 3320, 2130 }, Work = RepeatWork,
                                                                       Monitor = RepeatMonitor, Dpi = Dpi(variant()) },
                AskContrast = () => Is(variant(), "contrast"), AskReduced = () => Is(variant(), "reduced"), AskAppsLight = () => true,
                AskTextScale = () => (double)variant()["text"],
                MakeMenu = () => RepeatMenu.Made(log, clock, variant),
            };
        }

        private void Deliver()
        {
            while (SurfaceScreen.Posted.Count > 0)
            {
                long[] next = SurfaceScreen.Posted[0];
                SurfaceScreen.Posted.RemoveAt(0);
                if (next[0] == popup.Hwnd.ToInt64()) popup.Message((int)next[1], next[2], next[3]);
            }
        }

        private static Dictionary<string, object> Unread(Dictionary<string, object> given)
        {
            var found = new Dictionary<string, object>(given);
            found["read"] = false;
            return found;
        }

        private void Frames(int count)
        {
            for (int i = 0; i < count; i++)
            {
                Clock += 0.033;
                popup.Message(SurfaceNative.WM_TIMER, PopupWindow.TimerFrame, 0);
                Deliver();
            }
        }

        private long Client(int[] at)
        {
            int[] offset = popup.ClientOffset();
            return Point(at[0] - offset[0], at[1] - offset[1]);
        }

        internal override void Once(int i)
        {
            variant = At(i);
            Look(variant);
            popup.SetStrings(Map(variant, "strings"), Text(variant, "locale"), null);
            Deliver();
            // Asked for before the core's read is in: it waits its second for it, opens on what there is, then the read comes.
            popup.Snapshot(Unread(Map(variant, "popup")));
            popup.Show();
            Deliver();
            if (popup.PendingShow == null) throw new InvalidOperationException("the popup did not wait");
            Did("first read waited for");
            popup.Message(SurfaceNative.WM_TIMER, PopupWindow.TimerFirst, 0);
            popup.Snapshot(Map(variant, "popup"));
            Deliver();
            if (!popup.Visible) throw new InvalidOperationException("the popup did not open");
            Frames(16);
            SurfaceTarget check = null;
            int[] where = null;
            foreach (KeyValuePair<object, int[]> target in new List<KeyValuePair<object, int[]>>(popup.Plan.Targets))
            {
                popup.Message(SurfaceNative.WM_MOUSEMOVE, 0, Client(Middle(target.Value)));
                Frames(2);
                var one = target.Key as SurfaceTarget;
                if (check != null || one == null || one.Name != "check") continue;
                check = one;
                where = Middle(target.Value);
            }
            popup.Message(SurfaceNative.WM_MOUSELEAVE, 0, 0);
            Today += 1;
            popup.Message(SurfaceNative.WM_TIMER, PopupWindow.TimerTick, 0);
            if (check != null)
            {
                popup.Message(SurfaceNative.WM_LBUTTONDOWN, 0, Client(where));
                popup.Message(SurfaceNative.WM_LBUTTONUP, 0, Client(where));
                Deliver();
                Did("pressed");
                Frames(3);
                popup.Message(SurfaceNative.WM_CONTEXTMENU, 0, Client(Middle(popup.Plan.Rows[0].Value)));
                Clock += 0.1;
                Did("row menu");
            }
            popup.Snapshot(Map(At(i + 1), "popup"));
            Frames(10);
            popup.Message(SurfaceNative.WM_KEYDOWN, SurfaceNative.VK_TAB, 0);
            Frames(2);
            popup.Hide();
            Deliver();
            Clock += 5;
        }

        internal override void Settle()
        {
            // What the last variant left for the next: each reading is taken after a whole turn, on the same one.
            popup.Snapshot(Map(variant, "popup"));
        }

        protected override void End() { popup.Dispose(); }
    }

    /// The icon's menu: opened at the pointer and faded in, the pointer over every item, a submenu rested on, the arrow keys,
    /// and closed - by a choice, by Escape or quietly, in turn.
    internal sealed class RepeatMenu : RepeatSurface
    {
        private MenuWindow menu;
        private Dictionary<string, object> variant;
        private int chosen;

        internal static MenuWindow Made(Action<string> log, Func<double> clock, Func<Dictionary<string, object>> variant)
        {
            // No Attach (SurfaceAccess): its Telling would speak to this PC's own screen reader. SurfaceScreen.Tell records.
            return new MenuWindow(log)
            {
                Monotonic = clock, Telling = SurfaceScreen.Tell, AskAppsLight = () => true,
                ScreenReader = at => new MenuWindow.MenuScreen { Cursor = at ?? new[] { 3320, 2100 }, Dpi = Dpi(variant()), Work = RepeatWork },
                AskContrast = () => Is(variant(), "contrast"), AskReduced = () => Is(variant(), "reduced"),
                AskTextScale = () => (double)variant()["text"],
            };
        }

        protected override void Begin() { menu = Made(Log, () => Clock, () => variant); }

        private void Fade(MenuWindow window)
        {
            for (int i = 0; i < 20 && window.FadeWay != null; i++)
            {
                Clock += 0.031;
                window.Message(SurfaceNative.WM_TIMER, MenuWindow.FadeTimer, 0);
            }
        }

        internal override void Once(int i)
        {
            variant = At(i);
            Look(variant);
            Dictionary<string, object> strings = Map(variant, "strings");
            var snapshots = (List<object>)Task["snapshots"];
            List<object> entries = TrayIcon.MenuItems((Dictionary<string, object>)snapshots[i % snapshots.Count], strings, Today, true,
                                                      i % 2 == 0 ? "sleep" : null, true);
            // A submenu, which the icon's menu has none of: the row menu's own, under an item of this one.
            var rows = (List<object>)Task["submenu"];
            entries.Add(new Dictionary<string, object> { { "id", 90 }, { "text", "..." }, { "enabled", true }, { "checked", false }, { "items", rows } });
            if (!menu.Open(entries, strings, Text(variant, "locale"), "", id => chosen++)) throw new InvalidOperationException("no menu");
            Fade(menu);
            int[] last = null;
            foreach (KeyValuePair<object, int[]> target in new List<KeyValuePair<object, int[]>>(menu.Plan.Targets))
            {
                last = Middle(target.Value);
                menu.Message(SurfaceNative.WM_MOUSEMOVE, 0, Point(last[0], last[1]));
            }
            menu.Message(SurfaceNative.WM_TIMER, MenuWindow.HoverTimer, 0);
            if (menu.Child == null || !menu.Child.Visible) throw new InvalidOperationException("no submenu");
            Did("submenu");
            Fade(menu.Child);
            foreach (KeyValuePair<object, int[]> target in new List<KeyValuePair<object, int[]>>(menu.Child.Plan.Targets))
            {
                int[] at = Middle(target.Value);
                menu.Child.Message(SurfaceNative.WM_MOUSEMOVE, 0, Point(at[0], at[1]));
            }
            menu.Message(SurfaceNative.WM_KEYDOWN, SurfaceNative.VK_ESCAPE, 0);
            menu.Message(SurfaceNative.WM_KEYDOWN, SurfaceNative.VK_DOWN, 0);
            menu.Message(SurfaceNative.WM_KEYDOWN, SurfaceNative.VK_UP, 0);
            if (i % 3 == 0)
            {
                menu.Message(SurfaceNative.WM_KEYDOWN, MenuWindow.VK_HOME, 0);
                menu.Message(SurfaceNative.WM_KEYDOWN, SurfaceNative.VK_RETURN, 0);
                Did("chosen");
            }
            else if (i % 3 == 1) menu.Message(SurfaceNative.WM_KEYDOWN, SurfaceNative.VK_ESCAPE, 0);
            else menu.Close(true);
            if (menu.Visible) throw new InvalidOperationException("the menu stays");
            Fade(menu.Child);
            Fade(menu);
            Clock += 1;
        }

        protected override void End() { menu.Destroy(); }
    }

    /// One notification card drawn offscreen: made, entered, breathing, a button pointed at, left and let go.
    internal sealed class RepeatCard : RepeatSurface
    {
        internal override void Once(int i)
        {
            Dictionary<string, object> variant = At(i);
            using (var card = new NoticeCard(null, Map(variant, "card"), "t", false, 3000, 0, Dpi(variant), RepeatWork, Drawn(variant), false, null))
            {
                for (double ms = 0; ms < 600; ms += 48) card.Paint(ms);
                for (double ms = 600; ms < 3000; ms += 160) if (card.Breathe(ms)) Did("breath");
                if (card.Plan.Targets.Count > 0)
                {
                    card.Hover = card.Plan.Targets[0].Key;
                    card.Redraw();
                }
                card.Motion.Retire(3600);
                for (double ms = 3600; ms < 3900; ms += 48) card.Paint(ms);
                Did("card");
            }
        }
    }

    /// The card stack as the icon hosts it: four cards, one in the place of another about the same conversation, one pushed out
    /// by the newest; the pointer over one, a button pressed, and the rest held until they leave.
    internal class RepeatStack : RepeatSurface
    {
        protected CardStack stack;
        protected Dictionary<string, object> variant;
        private int looked, number;

        protected override void Begin()
        {
            stack = new CardStack
            {
                Log = Hear,
                Actions = new RepeatPosts(), Worker = work => work(), Clock = () => Clock, Appearance = () => Drawn(variant),
                Locate = () => new CardStack.CardScreen { Anchor = RepeatIconBox, Work = RepeatWork, Monitor = RepeatMonitor, Dpi = Dpi(variant) },
                Focus = () => new Dictionary<string, object> { { "front_class", "Window" + looked++ % 2 }, { "front_process", "a.exe" }, { "focus_class", null } },
                Holding = () => 3000,
            };
            stack.Create();
        }

        protected virtual void Hear(string line)
        {
            if (line.StartsWith("notification card: the keyboard moved", StringComparison.Ordinal)) Did("focus line");
            else Log(line);
        }

        private void Run(double ms, double step)
        {
            for (double gone = 0; gone < ms && stack.Cards.Count > 0; gone += step)
            {
                Clock += step;
                // A still card waits on the one timer, a moving one on the other: each as the stack set it.
                stack.Message(stack.Hwnd, SurfaceNative.WM_TIMER, stack.FrameRunning ? CardStack.TimerFrame : CardStack.TimerWait, 0);
                if (!stack.FrameRunning) Did("waited");
            }
        }

        protected Dictionary<string, object> Notice(string key)
        {
            return new Dictionary<string, object> { { "id", "n" + number++ % 8 }, { "key", key }, { "title", "t" }, { "stays", false },
                                                    { "view", variant["card"] }, { "letters", null } };
        }

        private NoticeCard Show(string key)
        {
            NoticeCard card = stack.Show(Notice(key));
            if (card == null) throw new InvalidOperationException("no card");
            Did("card");
            return card;
        }

        internal override void Once(int i)
        {
            variant = At(i);
            Show("a");
            Run(500, 100);
            Show("b");
            Show("a");
            Run(600, 150);
            stack.Message(stack.Hwnd, SurfaceNative.WM_TIMER, CardStack.TimerFocus, 0);
            Show("c");
            NoticeCard newest = Show("d");
            Run(900, 150);
            int[] at = Middle(newest.Plan.Targets.Count > 0 ? newest.Plan.Targets[0].Value : new[] { 0, 0, newest.Size[0], newest.Size[1] });
            IntPtr body = newest.Body.Hwnd;
            stack.Message(body, SurfaceNative.WM_MOUSEMOVE, 0, Point(at[0], at[1]));
            Run(300, 150);
            stack.Message(body, SurfaceNative.WM_MOUSELEAVE, 0, 0);
            stack.Message(body, SurfaceNative.WM_LBUTTONDOWN, 0, Point(at[0], at[1]));
            stack.Message(body, SurfaceNative.WM_LBUTTONUP, 0, Point(at[0], at[1]));
            Run(60000, 250);
            if (stack.Cards.Count > 0 || stack.Windows.Count > 0) throw new InvalidOperationException("a card stays");
        }

        protected override void End() { stack.Dispose(); }
    }

    /// A card made and then refused its place (here: a screen with no monitor rectangle to place it on), one a repetition.
    internal sealed class RepeatRefused : RepeatStack
    {
        protected override void Hear(string line)
        {
            if (line.StartsWith("notification card unavailable (", StringComparison.Ordinal)) Did("refused");
            else Log(line);
        }

        internal override void Once(int i)
        {
            variant = At(i);
            var nowhere = new CardStack.CardScreen { Anchor = RepeatIconBox, Work = RepeatWork, Monitor = null, Dpi = Dpi(variant) };
            if (stack.Show(Notice("a"), nowhere) != null || stack.Cards.Count > 0) throw new InvalidOperationException("the card found a place");
        }
    }

    /// A popup a screen reader asked for its object, then the popup gone, as one remade after a failure is. The object is asked
    /// for as WM_GETOBJECT's answer makes it, and taken as the screen reader's side takes it; the one hook of Attach's that
    /// would raise a real accessibility event (Speaking) is put back as it was.
    internal sealed class RepeatAsked : RepeatSurface
    {
        [System.Runtime.InteropServices.DllImport("oleacc.dll")]
        private static extern int ObjectFromLresult(IntPtr answer, ref Guid riid, IntPtr wParam, out IntPtr found);

        internal override void Once(int i)
        {
            Dictionary<string, object> variant = At(i);
            Look(variant);
            using (PopupWindow popup = RepeatPopup.Made(Log, () => Clock, () => Today, () => variant))
            {
                var speaking = popup.Speaking;
                SurfaceAccess.Attach(popup);
                popup.Speaking = speaking;
                popup.Snapshot(Map(variant, "popup"));
                popup.Show();
                IntPtr? answer = popup.Accessible(popup, IntPtr.Zero, new IntPtr(SurfaceAccess.OBJID_CLIENT));
                if (!answer.HasValue || answer.Value.ToInt64() <= 0) throw new InvalidOperationException("no accessible object");
                Guid iid = SurfaceAccess.IidAccessible;
                IntPtr found;
                if (ObjectFromLresult(answer.Value, ref iid, IntPtr.Zero, out found) != 0) throw new InvalidOperationException("not taken");
                System.Runtime.InteropServices.Marshal.Release(found);
                Did("answered");
                popup.Hide();
            }
        }

        protected override void End() { SurfaceAccessHooks.Disconnecting = null; }
    }

    /// The pump's look at the file it was started from, four times a second for as long as the host runs: it changes nothing.
    internal sealed class RepeatLook : RepeatSurface
    {
        private HostPump pump;
        private Action look;

        internal override bool Quiet { get { return true; } }

        protected override void Begin()
        {
            pump = new HostPump(IntPtr.Zero, (string)Task["program"]) { MovedAside = () => Log("the program was found moved") };
            look = (Action)Delegate.CreateDelegate(typeof(Action), pump, "LookAtImage");
        }

        internal override void Once(int i) { look(); }
    }

    /// Every surface alive in one process, as in the host, each driven once a repetition and in another order each time: what
    /// only one after the other keeps. `refused` and `asked` are repeated alone.
    internal sealed class RepeatMixed : RepeatAction
    {
        private static readonly string[] Names = { "icon", "tip", "popup", "menu", "card", "stack", "look" };
        private readonly RepeatAction[] every = new RepeatAction[Names.Length];
        private readonly RepeatOrder order = new RepeatOrder();

        protected override void Begin()
        {
            Extra["seed"] = (double)order.Seed;
            for (int at = 0; at < every.Length; at++)
            {
                every[at] = RepeatSide.Make(Names[at]);
                every[at].Start(Task);
            }
        }

        internal override void Once(int i)
        {
            foreach (int at in order.Of(every.Length))
            {
                every[at].Repeat(i);
                // The record is the one the last to start set; each one's own is emptied.
                foreach (RepeatAction each in every) each.Between();
                Did(Names[at]);
            }
        }

        internal override void Settle() { foreach (RepeatAction each in every) each.Settle(); }

        protected override void End()
        {
            foreach (RepeatAction each in every)
            {
                each.Stop();
                foreach (string line in each.Said) Log(line);
            }
        }
    }
}
