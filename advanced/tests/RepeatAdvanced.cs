// ADVANCED-EDITION-CODE: in the advanced edition's tests, never the standard one's.
//
// The fast check's part for the advanced edition's Dashboard (tests/repeatcheck/RepeatWindow.cs): compiled with that edition's sources only.
using System;
using System.Collections.Generic;
using System.Windows.Forms;

namespace CodexAutoResume
{
    internal sealed partial class SettingsForm
    {
        static partial void RepeatEditionPages(List<string> pages) { pages.Add(AdvancedPageName); }

        partial void RepeatEditionShow(string name, ref bool shown)
        {
            if (name != AdvancedPageName) return;
            if (advancedWords == null) RepeatPump();
            ShowAdvanced();
            RepeatPump();
            shown = true;
        }

        /// The edition's own reads, which Settled knows nothing of.
        partial void RepeatEditionStill(ref bool still)
        {
            still = still && advancedWords != null && !advancedReading && (currentPage != AdvancedPageName || advancedListing != null);
        }

        private static Dictionary<string, object> RepeatSaid(params object[] pairs)
        {
            var said = new Dictionary<string, object>();
            for (int at = 0; at < pairs.Length; at += 2) said[(string)pairs[at]] = pairs[at + 1];
            return said;
        }

        /// Each wait of the edition's cards begun as its card begins it: its name, its timer, what begins it, and whether it
        /// has ended. The replies the first tick reads say that what was waited for is there (repeatwindow.py EDITION_SAYS).
        internal IEnumerable<RepeatWait> RepeatWaits()
        {
            yield return new RepeatWait("account wait", delegate
            {
                advancedOpen = AccountId;
                advancedAccount = RepeatSaid("switch", "waiting");
                WatchAccount();
                return accountTimer;
            }, () => !accountPolling && !accountTimer.Enabled);
            yield return new RepeatWait("accounts wait", delegate
            {
                advancedOpen = AccountsId;
                advancedAccounts = RepeatSaid("add_state", "waiting");
                WatchAccounts();
                return accountsTimer;
            }, () => !accountsPolling && !accountsTimer.Enabled);
            yield return new RepeatWait("report wait", delegate
            {
                advancedOpen = null;
                StartReportJob("one", JobBuild);
                return reportTimer;
            }, () => reportJob == null && !reportTimer.Enabled);
            yield return new RepeatWait("hourly wait", delegate
            {
                using (SoftNumber number = HourlyNumber())
                {
                    number.Spin.Value = number.Spin.Value == number.Spin.Maximum ? number.Spin.Value - 1 : number.Spin.Value + 1;
                    return hourlyTimer;
                }
            }, () => !hourlyTimer.Enabled);
            yield return new RepeatWait("chat wait", delegate
            {
                ShowChat();
                chatThread = "00000000-0000-4000-8000-000000000001";
                chatView = RepeatSaid("turns", new List<object> { RepeatSaid("status", "inProgress") });
                FillChatPage(null);
                return chatTimer;
            }, () => !chatReading && !chatTimer.Enabled);
        }
    }

    internal sealed class RepeatWait
    {
        internal readonly string Name;
        internal readonly Func<Timer> Begin;
        internal readonly Func<bool> Ended;
        internal RepeatWait(string name, Func<Timer> begin, Func<bool> ended) { Name = name; Begin = begin; Ended = ended; }
    }

    internal static partial class RepeatSide
    {
        static partial void EditionAction(string name, ref RepeatAction action) { if (name == "waits") action = new RepeatWaits(); }
    }

    /// Every wait of the advanced edition's cards, begun, ticked once and ended by the answer it reads.
    internal sealed class RepeatWaits : RepeatTimed
    {
        // A deliberate process-heap leak in this test executable only, once per complete round of waits.
        private readonly int leak = int.Parse(Environment.GetEnvironmentVariable("CAR_REPEAT_WAITS_LEAK") ?? "0");

        protected override void Begin()
        {
            Open(FormAt(0));
            Visit("advanced");
        }

        internal override void Once(int i)
        {
            foreach (RepeatWait wait in Form.RepeatWaits())
            {
                Timer timer = wait.Begin();
                if (timer == null || !timer.Enabled) throw new InvalidOperationException(wait.Name + " did not begin");
                Raised(timer);
                Until(wait.Name, wait.Ended);
                Form.RepeatPump();
                Did(wait.Name);
            }
            if (leak > 0) System.Runtime.InteropServices.Marshal.AllocHGlobal(leak);
            Form.RepeatShow("advanced");
            Form.RepeatPump();
        }
    }
}
