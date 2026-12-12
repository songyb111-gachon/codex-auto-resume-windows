// ADVANCED-EDITION-CODE: in the advanced edition's window, never the standard one's.
//
// Codex Auto Resume - what this PC proved of each narrowed feature, on the Dashboard's Diagnostics page (v0.6.27 beta.6;
// NARROW-TRY-DESIGN section 3, seat localproof).
//
// Where a measurement was not made on the version of Codex in force, a narrowed feature takes its careful route and records
// what each of its tries came to on this computer, per version (config/advanced/localproof.json). The status carries
// that record for the version in force as advanced.local_proof (surfaces::status, the same map Diagnostics' export
// carries): one entry per narrowed feature this edition offers - how many of its tries worked, did not work and could not
// be confirmed, and the last one with when. Diagnostics shows it as one card under the compatibility card (and under
// goal continuation's tries, which keep a record and a card of their own), across the page: its title once, then one line
// per feature, "none yet" for one not yet tried on this version. With nothing ever recorded, or a status that does not
// carry it (the standard edition, a world that keeps no record), there is no card and no heading. A record that is there
// but cannot be read is said in one line, with no features. The Compatibility card's Worked here line counts recoveries;
// this card counts the narrowed features' own tries, in the result words of goal continuation's card.
// Content-free, as the status is: a feature's name, numbers, a result word and a time - never a conversation, goal or
// queue id or a word of a conversation.
//
// It joins the page as the Goal tries card does (AdvancedGoalTries.cs): from each snapshot, into the page the standard
// window built, with no point of its own in the standard sources.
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
        // The card under Diagnostics' compatibility card (and the Goal tries card), while the page it was put on stands; its lines.
        private TableLayoutPanel localProofCard;
        private readonly List<Label> localProofLines = new List<Label>();
        // The last status's advanced.local_proof, or null while it carries none.
        private Dictionary<string, object> localProofShown;

        /// From each snapshot: what this PC proved, as the status carries it, written into Diagnostics where its page is built.
        private void LocalProofApplied(Dictionary<string, object> reply)
        {
            localProofShown = Map(Map(Map(reply, "status"), "advanced"), "local_proof");
            ShowLocalProof();
        }

        /// The card's lines, in the person's words: one per feature, or the one that says the record cannot be read; none
        /// where the status carries no record.
        internal List<string> LocalProofLines(Dictionary<string, object> shown)
        {
            var lines = new List<string>();
            if (shown == null) return lines;
            if (Equals(Get(shown, "readable"), false))
                lines.Add(Word("page.diagnostics.local_proof.unreadable", "This computer's record of what worked here cannot be read, so nothing in it is used until it can."));
            foreach (object item in Items(shown, "capabilities") ?? new List<object>())
            {
                var entry = item as Dictionary<string, object>;
                string capability = Str(entry, "capability");
                if (capability == null) continue;
                string feature = AdvancedName(capability);
                string last = LastTryWord(LastOfProof(Str(entry, "last")));
                if (last == null)
                {
                    lines.Add(Word("page.diagnostics.local_proof.none_yet", "{feature}: none yet", "feature", feature));
                    continue;
                }
                double at = Number(entry, "last_at");
                lines.Add(Word("page.diagnostics.local_proof.row", "{feature}: worked {worked}, did not work {did_not}, unknown {unknown}; last: {last}, {when}", "feature", feature)
                    .Replace("{worked}", Mirror.Embed(Whole(Get(entry, "verified")).ToString(CultureInfo.CurrentCulture)))
                    .Replace("{did_not}", Mirror.Embed(Whole(Get(entry, "contradicted")).ToString(CultureInfo.CurrentCulture)))
                    .Replace("{unknown}", Mirror.Embed(Whole(Get(entry, "unknown")).ToString(CultureInfo.CurrentCulture)))
                    .Replace("{last}", Mirror.Embed(last))
                    .Replace("{when}", at > 0 ? Mirror.Embed(ClockTime(at)) : "-"));
            }
            return lines;
        }

        /// The record's outcome word as goal continuation's card names its results (LastTryWord); null for none or a word
        /// the record does not know.
        private static string LastOfProof(string last)
        {
            if (last == "verified") return "worked";
            if (last == "contradicted") return "did_not";
            if (last == "unknown") return "unknown";
            return null;
        }

        /// The card on Diagnostics, made the first time there is something to say on the page now built, its lines written,
        /// and hidden - heading and all - while there is nothing to say.
        private void ShowLocalProof()
        {
            List<string> lines = LocalProofLines(localProofShown);
            TableLayoutPanel grid = DiagnosticsGrid();
            if (localProofCard != null && (grid == null || localProofCard.Parent != grid))
            {
                // The page it was on was built again (a language, a scale): the next card goes on the new one.
                localProofCard = null;
                localProofLines.Clear();
            }
            if (lines.Count == 0)
            {
                if (localProofCard != null) localProofCard.Visible = false;
                return;
            }
            if (grid == null) return;
            if (localProofCard == null)
            {
                localProofCard = MakeCard(Word("page.diagnostics.local_proof.title", "Worked here, by feature (this version of Codex)"));
                // Across the page under the compatibility card and the Goal tries card's row, which keep no gap under
                // themselves: the page gap over this one.
                localProofCard.Margin = Pad(0, Brand.PageGap, 0, 0);
                grid.Controls.Add(localProofCard, 0, 3);
                grid.SetColumnSpan(localProofCard, 2);
            }
            while (localProofLines.Count < lines.Count)
            {
                Label line = Value("");
                line.Anchor = AnchorStyles.Left | AnchorStyles.Right | AnchorStyles.Top;
                localProofCard.Controls.Add(line);
                localProofLines.Add(line);
            }
            for (int index = 0; index < localProofLines.Count; index++)
            {
                bool used = index < lines.Count;
                localProofLines[index].Text = used ? lines[index] : "";
                localProofLines[index].Visible = used;
            }
            localProofCard.Visible = true;
        }

        /// For the page's audit (AdvancedPageAudit.cs Look): the card's title and lines as shown, or null with no card shown.
        internal List<object> LocalProofLook()
        {
            if (localProofCard == null || !Soft.OwnVisible(localProofCard)) return null;
            var texts = new List<object>();
            foreach (Control each in localProofCard.Controls)
                if (each is Label && Soft.OwnVisible(each)) texts.Add(each.Text);
            return texts;
        }
    }
}
