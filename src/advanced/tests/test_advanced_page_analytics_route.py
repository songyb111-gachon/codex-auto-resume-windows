"""The Tokens card's sentence names the route its lifetime totals came from (v0.6.27 beta.6, seat ntc; NARROW-TRY-DESIGN
2.6 "the narrower route, decided at runtime", src/advanced/gui/AdvancedAnalytics.cs).

Where the bridge answers `route` "lifetime" with `route_by` "check" - this PC's own check of the counts did not hold up
twice in a row on a Codex MTOK has not settled - the card says so (`page.analytics.lifetime_checked`), not that the
counts were not measured to work. Without `route_by` (a FAIL made here, v0.6.26's every answer) it keeps
`page.analytics.lifetime_only`, and on the per-day route neither shows. The window is driven as the other page modules
drive it (pagecase.py); the analytics' answers are scripted, so nothing here reads a Codex home.

GUI test module: compiles real executables, so it runs on its own (gui_lock.sh).

    CODEX_AR_EDITION=advanced PYTHONPATH="src;src/advanced/src;tests" python -m unittest discover -s src/advanced/tests -p test_advanced_page_analytics_route.py
"""
from __future__ import annotations

from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

from pagecase import CSC, POWERSHELL, PageCase, fullest_analytics, snapshot  # noqa: E402

ANALYTICS = "usage_analytics"


def answer(changes=None):
    found = fullest_analytics()
    found.update(changes or {})
    return {"ok": True, "result": found}


@unittest.skipUnless(CSC.is_file() and POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class RouteSentenceTests(PageCase):
    @classmethod
    def shown(cls, bridge, changes):
        cls.watched(bridge, "usage_meter", state="armed")
        cls.watched(bridge, ANALYTICS, state="armed")
        script = cls.opening(bridge, "en")
        script["advanced-analytics"] = [answer(changes)]
        steps = [{"do": "snapshot", "reply": snapshot()}, {"do": "show"}, {"do": "choose", "id": ANALYTICS},
                 {"do": "look"}]
        return "en", {"script": script, "steps": steps}, {"words": script["advanced-words"][0]["result"]["words"]}

    @classmethod
    def scenario_route_checked(cls, bridge):
        """Lifetime totals this PC's check decided (MTOK unmeasured here)."""
        lifetime = fullest_analytics()
        return cls.shown(bridge, {"route": "lifetime", "route_by": "check", "measured": None, "behind": False,
                                  "projects": lifetime["projects"][1:]})

    @classmethod
    def scenario_route_measured(cls, bridge):
        """Lifetime totals a FAIL of MTOK decided: no route_by, v0.6.26's sentence."""
        lifetime = fullest_analytics()
        return cls.shown(bridge, {"route": "lifetime", "measured": "fail", "behind": False,
                                  "projects": lifetime["projects"][1:]})

    @classmethod
    def scenario_route_per_day(cls, bridge):
        """Per day: neither sentence, whatever route_by would say."""
        return cls.shown(bridge, {"route": "per_day", "route_by": "check", "behind": False})

    @staticmethod
    def card(look, title):
        return next((card for card in look["cards"] if card and card[0] == title), None)

    def tokens(self, name):
        result, expected = self.of(name)
        words = expected["words"]
        (shown,) = result["looks"]
        found = self.card(shown, words["page.analytics.tokens"].replace("{n}", "90"))
        self.assertIsNotNone(found, name)
        return found, words

    def test_lifetime_totals_this_pcs_check_decided_say_so(self):
        tokens, words = self.tokens("scenario_route_checked")
        self.assertIn(words["page.analytics.lifetime_checked"], tokens)
        self.assertNotIn(words["page.analytics.lifetime_only"], tokens)

    def test_lifetime_totals_a_measurement_decided_keep_v0626s_sentence(self):
        tokens, words = self.tokens("scenario_route_measured")
        self.assertIn(words["page.analytics.lifetime_only"], tokens)
        self.assertNotIn(words["page.analytics.lifetime_checked"], tokens)

    def test_per_day_says_neither(self):
        tokens, words = self.tokens("scenario_route_per_day")
        self.assertNotIn(words["page.analytics.lifetime_only"], tokens)
        self.assertNotIn(words["page.analytics.lifetime_checked"], tokens)


if __name__ == "__main__":
    unittest.main()
