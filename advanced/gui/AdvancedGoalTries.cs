// ADVANCED-EDITION-CODE: in the advanced edition's window, never the standard one's.
//
// Codex Auto Resume - goal continuation's tries on the Dashboard's Diagnostics page (v0.6.27 beta.2, #70; seat goaldiag).
//
// Where measurement M2b was never made on a version of Codex, goal continuation tries the Goal channel and records what
// each try came to, per version (config/advanced/goaltries.json; GOAL-FALLBACK-DESIGN 2.4 and 4). The status carries that
// record as advanced.goal_tries (surfaces::status, the same map Diagnostics' export carries): every version tried, how
// many tries worked, did not work and could not be confirmed, and the last one with when. Diagnostics shows it as one
// card under the compatibility card, across the page: its title once, then one line per version. With no try ever made,
// or a status that does not carry it (the standard edition, a world that cannot try), there is no card and no heading.
// A record that is there but cannot be read stops every try; the card then says so, in one line, with no versions.
// Content-free, as the status is: a version, numbers, a result word and a time - never a conversation, goal or queue id
// or a word of a conversation.
//
// It joins the page as the status feed's line joins Right now (AdvancedCourier.cs FeedApplied): from each snapshot, into
// the page the standard window built, with no point of its own in the standard sources.
//
// C# 5 (the in-box compiler), as the rest of the window.

using System;
using System.Collections.Generic;
using System.Globalization;
using System.Windows.Forms;

namespace CodexAutoResume
{
    internal sealed partial class SettingsForm
    {
        // The card under Diagnostics' compatibility card, while the page it was put on stands; its lines.
        private TableLayoutPanel goalTriesCard;
        private readonly List<Label> goalTriesLines = new List<Label>();
        // The last status's advanced.goal_tries, or null while it carries none.
        private Dictionary<string, object> goalTriesShown;

        /// From each snapshot: the tries as the status carries them, written into Diagnostics where its page is built.
        private void GoalTriesApplied(Dictionary<string, object> reply)
        {
            goalTriesShown = Map(Map(Map(reply, "status"), "advanced"), "goal_tries");
            ShowGoalTries();
        }

        /// The card's lines, in the person's words: one per version tried, or the one that says the record cannot be read;
        /// none where the status carries no tries.
        internal List<string> GoalTriesLines(Dictionary<string, object> shown)
        {
            var lines = new List<string>();
            if (shown == null) return lines;
            if (Equals(Get(shown, "unreadable"), true))
                lines.Add(Word("page.diagnostics.goal_tries.unreadable", "The record of these tries on this computer cannot be read, so no try is made until it can."));
            foreach (object entry in Items(shown, "engines") ?? new List<object>())
            {
                var engine = entry as Dictionary<string, object>;
                string name = Str(engine, "engine");
                string last = LastTryWord(Str(engine, "last"));
                if (name == null || last == null) continue;
                double at = Number(engine, "last_at");
                lines.Add(Word("page.diagnostics.goal_tries.row", "{engine}: worked {worked}, did not work {did_not}, unknown {unknown}; last: {last}, {when}", "engine", name)
                    .Replace("{worked}", Mirror.Embed(Whole(Get(engine, "worked")).ToString(CultureInfo.CurrentCulture)))
                    .Replace("{did_not}", Mirror.Embed(Whole(Get(engine, "did_not")).ToString(CultureInfo.CurrentCulture)))
                    .Replace("{unknown}", Mirror.Embed(Whole(Get(engine, "unknown")).ToString(CultureInfo.CurrentCulture)))
                    .Replace("{last}", Mirror.Embed(last))
                    .Replace("{when}", at > 0 ? Mirror.Embed(ClockTime(at)) : "-"));
            }
            return lines;
        }

        /// What the last try came to, in the person's words; null for a word the record does not know.
        private string LastTryWord(string last)
        {
            if (last == "worked") return Word("page.diagnostics.goal_tries.last.worked", "worked");
            if (last == "did_not") return Word("page.diagnostics.goal_tries.last.did_not", "did not work");
            if (last == "unknown") return Word("page.diagnostics.goal_tries.last.unknown", "unknown");
            return null;
        }

        /// The card on Diagnostics, made the first time there is something to say on the page now built, its lines written,
        /// and hidden - heading and all - while there is nothing to say.
        private void ShowGoalTries()
        {
            List<string> lines = GoalTriesLines(goalTriesShown);
            TableLayoutPanel grid = DiagnosticsGrid();
            if (goalTriesCard != null && (grid == null || goalTriesCard.Parent != grid))
            {
                // The page it was on was built again (a language, a scale): the next card goes on the new one.
                goalTriesCard = null;
                goalTriesLines.Clear();
            }
            if (lines.Count == 0)
            {
                if (goalTriesCard != null) goalTriesCard.Visible = false;
                return;
            }
            if (grid == null) return;
            if (goalTriesCard == null)
            {
                goalTriesCard = MakeCard(Word("page.diagnostics.goal_tries.title", "Goal continuation tries (M2b not measured)"));
                // Across the page under the compatibility card, which keeps no gap under itself: the page gap over this one.
                goalTriesCard.Margin = Pad(0, Brand.PageGap, 0, 0);
                grid.Controls.Add(goalTriesCard, 0, 2);
                grid.SetColumnSpan(goalTriesCard, 2);
            }
            while (goalTriesLines.Count < lines.Count)
            {
                Label line = Value("");
                line.Anchor = AnchorStyles.Left | AnchorStyles.Right | AnchorStyles.Top;
                goalTriesCard.Controls.Add(line);
                goalTriesLines.Add(line);
            }
            for (int index = 0; index < goalTriesLines.Count; index++)
            {
                bool used = index < lines.Count;
                goalTriesLines[index].Text = used ? lines[index] : "";
                goalTriesLines[index].Visible = used;
            }
            goalTriesCard.Visible = true;
        }

        /// The grid Diagnostics' cards stand in, once its page is built with its compatibility card; null before.
        private TableLayoutPanel DiagnosticsGrid()
        {
            Control page;
            if (compatOverall == null || !pages.TryGetValue("diagnostics", out page) || page == null || !page.Contains(compatOverall))
                return null;
            Control at = compatOverall;
            while (at != null && at.Parent != page) at = at.Parent;
            return at as TableLayoutPanel;
        }

        /// For the page's audit (AdvancedPageAudit.cs Look): the card's title and lines as shown, or null with no card shown.
        internal List<object> GoalTriesLook()
        {
            if (goalTriesCard == null || !Soft.OwnVisible(goalTriesCard)) return null;
            var texts = new List<object>();
            foreach (Control each in goalTriesCard.Controls)
                if (each is Label && Soft.OwnVisible(each)) texts.Add(each.Text);
            return texts;
        }
    }
}
