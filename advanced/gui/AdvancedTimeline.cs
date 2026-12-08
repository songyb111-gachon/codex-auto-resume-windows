// ADVANCED-EDITION-CODE: in the advanced edition's window, never the standard one's.
//
// Codex Auto Resume - the Timeline dialog's reason for a Goal try taken back (v0.6.27-beta.2).
//
// The Timeline lists each event of a recovery's journal with the state it moved to; the journal's own reason is not shown
// (BuildTimeline), a closed vocabulary for logs and tools. One reason is a person's to read: Goal continuation, tried where
// M2b was not measured (#70), takes its continuation back when Codex did not take it in time (the journal's `withdraw`, its
// reason `channel_not_taken`), and the ordinary continuation is sent once nothing ran. That line says so in its Detail cell,
// in the person's language, in the sentence core's words keep for the same reason (car-words, its beta module), carried to this
// window by advanced-words as `page.timeline.channel_not_taken`.
//
// Every other line - and the standard window, which never writes this reason and has no body for the point - is as it was.
//
// C# 5 (the in-box compiler), as the rest of the window.

using System;
using System.Collections.Generic;
using System.Windows.Forms;

namespace CodexAutoResume
{
    internal sealed partial class SettingsForm
    {
        /// The journal's reason for a continuation the Goal try took back (vocab_beta: CHANNEL_NOT_TAKEN), and the event it is
        /// written with.
        internal const string ChannelNotTaken = "channel_not_taken";
        private const string TimelineWithdraw = "withdraw";

        /// The words of the Detail cell of that line, in the English the catalog's `page.timeline.channel_not_taken` is made
        /// from, for a window this edition has not answered yet (Word).
        internal const string ChannelNotTakenWords =
            "Taken back: Codex did not take the continuation in time. It is sent the ordinary way once nothing ran.";

        /// One line of the Timeline has been written from `item`, an event of the journal (TimelineLineWritten): the one
        /// that took a Goal try's continuation back says why, in its Detail cell, where the state it moved to stood.
        partial void TimelineLineWritten(Dictionary<string, object> item, ListViewItem line)
        {
            if (item == null || line == null || line.SubItems.Count < 3) return;
            if (Str(item, "code") != TimelineWithdraw || Str(item, "reason") != ChannelNotTaken) return;
            line.SubItems[2].Text = Word("page.timeline.channel_not_taken", ChannelNotTakenWords);
        }
    }
}
