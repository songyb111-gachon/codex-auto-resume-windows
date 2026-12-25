// ADVANCED-EDITION-CODE: in the advanced edition's window, never the standard one's.
//
// Codex Auto Resume - Start the 5-hour window early on the Advanced features page (v0.6.20, window_anchor).
//
// Its card says the reset its last start fixed - "Next reset fixed at 12:20." - under where it stands, while it stands
// on and that reset is still ahead (the status's advanced.window_anchor, engine/anchor.view). Its choices are the
// page's own controls: each time of day a drop-down of Off and every half hour, with Custom... opening the Settings
// page's clock dialog for any minute (a time is held as its minute of the day plus two, Off as 1), and Start right after
// a reset a switch, as every on-or-off choice of the window is; and while it is on with neither a time nor that switch, its card
// says it starts nothing (v0.6.20-beta.4). The request itself is the watcher's: nothing here
// starts it.
//
// v0.6.27-beta.8 (Discussion #76): beside the reset, when it last started a window, how that start's request ended and,
// where Codex reported them, that turn's tokens (the status's advanced.window_anchor_last, car-adv surfaces::anchor_last;
// a core that sends none shows no line). And each feature whose lines in the watcher's log carry words of their own -
// this one, the weekly update check and the power action after tasks - has View logs... on its head card, opening the
// Log dialog with those words filled in (LogWordsOf, BuildLogsButton).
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
        private const string AnchorId = "window_anchor";
        // How far a time of day is shifted to be held as a whole number from 1 (1 itself is off; engine/anchor.py).
        private const int AnchorShift = 2;

        // The last status's window_anchor times (advanced.window_anchor), or null while it is off.
        private Dictionary<string, object> anchorShown;

        // Its last start (advanced.window_anchor_last, v0.6.27-beta.8), or null: before any, while it is off, from an
        // older core.
        private Dictionary<string, object> anchorLast;

        // That the watcher running now started without crash restart's supervisor (advanced.crash_restart, v0.6.23).
        private const string CrashId = "crash_restart";
        private Dictionary<string, object> crashShown;

        /// From each snapshot: the reset window_anchor's last start fixed, as the status carries it, or none.
        private void AnchorApplied(Dictionary<string, object> reply)
        {
            anchorShown = Map(Map(Map(reply, "status"), "advanced"), AnchorId);
            anchorLast = Map(Map(Map(reply, "status"), "advanced"), AnchorLastKey);
            crashShown = Map(Map(Map(reply, "status"), "advanced"), CrashId);
        }

        /// What the card shows of it, for ShowAdvancedDetail's "built again only when it changed".
        private string AnchorShownText(Dictionary<string, object> item)
        {
            if (Str(item, "id") == CrashId) return Get(crashShown, "unsupervised") as string ?? "";
            return Str(item, "id") == AnchorId
                ? (AnchorText() ?? "") + "\n" + (AnchorLastText() ?? "") + "\n" + (AnchorRetryText() ?? "") : "";
        }

        /// "Next reset fixed at HH:MM." while a fixed reset is ahead, or null.
        private string AnchorText()
        {
            object fixedAt = Get(anchorShown, "fixed_at");
            if (!(fixedAt is double) || (double)fixedAt <= Now()) return null;
            return Word("page.anchor.fixed", "Next reset fixed at {time}.", "time", ClockTime((double)fixedAt));
        }

        private const string AnchorLastKey = "window_anchor_last";

        /// v0.6.27-beta.8: "Last start: HH:MM." and how its request ended, then the turn's tokens where Codex reported both
        /// counts and the request has ended; or null with no start in the status. A result this window does not know is
        /// the start alone.
        private string AnchorLastText()
        {
            double at = Number(anchorLast, "at");
            if (at <= 0) return null;
            string time = ClockTime(at);
            string result = Str(anchorLast, "result");
            string said;
            if (result == "fixed")
                said = Word("page.anchor.last.fixed", "Last start: {time}. The 5-hour window started.", "time", time);
            else if (result == "unfixed")
                said = Word("page.anchor.last.unfixed",
                            "Last start: {time}. The request finished, but the 5-hour window did not show as started.", "time", time);
            else if (result == "failed")
                said = Word("page.anchor.last.failed", "Last start: {time}. The request ended with an error.", "time", time);
            else if (result == "timed_out")
                said = Word("page.anchor.last.timed_out",
                            "Last start: {time}. The request did not finish within 2 minutes and was ended.", "time", time);
            else return Word("page.anchor.last.started", "Last start: {time}.", "time", time);
            double input = Number(anchorLast, "input_tokens"), output = Number(anchorLast, "output_tokens");
            if (input < 1 || output < 1) return said;
            return said + " " + Word("page.anchor.last.tokens", "Codex reported {input} input and {output} output tokens for it.")
                .Replace("{input}", Mirror.Embed(((long)input).ToString("N0", CultureInfo.CurrentCulture)))
                .Replace("{output}", Mirror.Embed(((long)output).ToString("N0", CultureInfo.CurrentCulture)));
        }

        /// An occasion a passing failure holds open (v0.6.23): "trying again until HH:MM" while it lasts; or, once the last
        /// one ended with nothing started, that it stopped and when it starts again; or null.
        private string AnchorRetryText()
        {
            object until = Get(anchorShown, "retry_until");
            if (until is double && (double)until > Now())
                return Word("page.anchor.retrying", "It could not start the window just now, and tries again every 5 minutes until {time}.",
                            "time", ClockTime((double)until));
            if (!(Get(anchorShown, "stopped_at") is double)) return null;
            return Word("page.anchor.stopped",
                        "It stopped trying with nothing started. It starts again the next time the 5-hour window runs, or at a time you picked.");
        }

        /// Its lines on the head card, under where it stands: only for window_anchor. The reset its last start fixed, in the
        /// ink, while one is ahead; and, in the accent as every line that asks something of the person is, that it starts
        /// nothing while it is on with no time picked and Start right after a reset off (AnchorNeedsOccasion).
        private void BuildAnchorLine(Dictionary<string, object> item, TableLayoutPanel head)
        {
            if (Str(item, "id") == CrashId && Get(crashShown, "unsupervised") is string)
            {
                Label unsupervised = HelpText(Word("page.crash.unsupervised",
                    "This watcher started without crash restart, because whether that feature is on could not be read at that moment. It applies again from the watcher's next start."));
                unsupervised.ForeColor = Accent;
                unsupervised.Margin = Pad(0, Brand.SpaceS, 0, 0);
                head.Controls.Add(unsupervised);
            }
            if (Str(item, "id") != AnchorId) return;
            string text = AnchorText();
            if (text != null)
            {
                Label line = HelpText(text);
                line.ForeColor = Ink;
                line.Margin = Pad(0, Brand.SpaceS, 0, 0);
                head.Controls.Add(line);
            }
            // v0.6.27-beta.8: its last start, beside the reset it fixed, in the same ink.
            string started = AnchorLastText();
            if (started != null)
            {
                Label line = HelpText(started);
                line.ForeColor = Ink;
                line.Margin = Pad(0, Brand.SpaceS, 0, 0);
                head.Controls.Add(line);
            }
            string retry = AnchorRetryText();
            if (retry != null)
            {
                Label said = HelpText(retry);
                said.ForeColor = Ink;
                said.Margin = Pad(0, Brand.SpaceS, 0, 0);
                head.Controls.Add(said);
            }
            if (!AnchorNeedsOccasion(item)) return;
            Label needs = HelpText(Word("page.anchor.needs_occasion",
                "It starts nothing until you pick a start time or turn on Start right after a reset."));
            needs.ForeColor = Accent;
            needs.Margin = Pad(0, Brand.SpaceS, 0, 0);
            head.Controls.Add(needs);
        }

        /// v0.6.27-beta.8 (Discussion #76): the words every line a feature writes in the watcher's log carries, for its View
        /// logs... - window_anchor's "window anchor: " and idle_update_check's "weekly update check: " (each line's prefix),
        /// and the power action's (PowerLogWords), which the tasks it waits for arm - or null for a feature with no lines of
        /// its own, which gets no button.
        internal static string LogWordsOf(string id)
        {
            if (id == AnchorId) return "window anchor";
            if (id == "idle_update_check") return "weekly update check";
            if (id == PowerTasksId) return PowerLogWords;
            return null;
        }

        // The open feature's View logs..., or null where it has none.
        private Button advancedLogs;

        /// Its View logs... at the end of its head card, where it has lines of its own; whatever state it is in, as its
        /// lines stay in the log after it is turned off.
        private void BuildLogsButton(Dictionary<string, object> item, TableLayoutPanel head)
        {
            advancedLogs = null;
            string id = Str(item, "id");
            string words = LogWordsOf(id);
            if (words == null) return;
            advancedLogs = LogsButton(words, AdvancedName(id));
            advancedLogs.Margin = Pad(0, Brand.SpaceS, 0, 4);
            head.Controls.Add(advancedLogs);
        }

        /// Whether it is on with no occasion to start a window at: none of its three times of day picked and Start right
        /// after a reset off, as the options the list carries say. A choice the list does not carry is not guessed at.
        private static bool AnchorNeedsOccasion(Dictionary<string, object> item)
        {
            if (Str(item, "id") != AnchorId || Str(item, "state") != StateArmed) return false;
            List<object> options = Items(item, "options");
            if (options == null) return false;
            int times = 0, afterReset = 0;
            foreach (object entry in options)
            {
                var option = entry as Dictionary<string, object>;
                string key = Str(option, "key");
                if (key == null) continue;
                if (IsAnchorTime(key))
                {
                    times++;
                    if (Whole(Get(option, "value")) >= AnchorShift) return false;
                }
                else if (key == "anchor_after_reset")
                {
                    afterReset++;
                    if (AnchorAfterResetOn(option)) return false;
                }
            }
            return times > 0 && afterReset > 0;
        }

        /// Whether Start right after a reset is on in the list's choice: it is, unless a person turned it off - a choice
        /// that carries no value reads as on, the default (registry.py), as the watcher reads it.
        private static bool AnchorAfterResetOn(Dictionary<string, object> option)
        {
            object value = Get(option, "value");
            return value == null || Whole(value) == SwitchOn;
        }

        /// Whether a choice is one of its times of day.
        private static bool IsAnchorTime(string key)
        {
            return key != null && key.StartsWith("anchor_at_", StringComparison.Ordinal);
        }

        /// A time choice's value as the drop-down says it: Off, or HH:MM.
        private string AnchorTimeText(int value)
        {
            if (value < AnchorShift || value > 1439 + AnchorShift) return Word("page.option.off", "Off");
            int minute = value - AnchorShift;
            return (minute / 60).ToString("00", CultureInfo.InvariantCulture) + ":" +
                   (minute % 60).ToString("00", CultureInfo.InvariantCulture);
        }

        /// A held value as the clock dialog starts from ("HH:MM"), or null for Off.
        private static string AnchorClock(string held)
        {
            int value;
            if (held == null || !int.TryParse(held, NumberStyles.None, CultureInfo.InvariantCulture, out value) ||
                value < AnchorShift || value > 1439 + AnchorShift) return null;
            int minute = value - AnchorShift;
            return (minute / 60).ToString("00", CultureInfo.InvariantCulture) + ":" +
                   (minute % 60).ToString("00", CultureInfo.InvariantCulture);
        }

        /// What the clock dialog answered ("HH:MM") as the value a time choice holds, or null for one that is no time.
        private static string AnchorValue(string typed)
        {
            string[] parts = (typed ?? "").Split(':');
            int hour, minute;
            if (parts.Length != 2 || !int.TryParse(parts[0], NumberStyles.None, CultureInfo.InvariantCulture, out hour) ||
                !int.TryParse(parts[1], NumberStyles.None, CultureInfo.InvariantCulture, out minute) ||
                hour > 23 || minute > 59) return null;
            return (hour * 60 + minute + AnchorShift).ToString(CultureInfo.InvariantCulture);
        }
    }
}
