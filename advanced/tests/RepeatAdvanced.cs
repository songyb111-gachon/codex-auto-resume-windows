// ADVANCED-EDITION-CODE: in the advanced edition's tests, never the standard one's.
//
// The fast check's part for the advanced edition's Dashboard (tests/repeatcheck/RepeatWindow.cs): compiled with that edition's sources only.
using System.Collections.Generic;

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
    }
}
