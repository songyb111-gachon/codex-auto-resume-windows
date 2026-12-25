# ADVANCED-EDITION-CODE: in the advanced edition's tree, never the standard one's.
"""v0.6.27-beta.8, GitHub Discussion #76 (the maintainer, 2026-12-14, "0.6.27 beta.8에 같이 넣자"), on the Advanced features
page, in the window itself.

Item 2: Start the 5-hour window early says when it last started a window and how that request ended - and the tokens Codex
reported for it, where it reported both counts - from status.advanced.window_anchor_last (car-adv surfaces::status, beside
the tag's window_anchor view, which stays as it was); a status without it (an older core, or no start yet) says nothing.
Sleep or shut down after tasks you pick says how the power action last ended - the one record the Settings card shows too -
in the Settings card's words, but for an end because not everything ended as chosen, said in words that fit tasks.

Item 3: each feature with log lines of its own has View logs..., which opens the Log dialog with its words filled in - the
anchor's "window anchor", the weekly update check's "weekly update check", the tasks card's "power action" - and a feature
whose only lines are the general hook-error line has none. The audited window opens no dialog: it notes what was asked.

Driven through the page's own hooks with the real bridge's answers, made in a home of its own; nothing here reads the real
installation or a real Codex, and the window is never shown.

GUI test module: compiles real executables, so it runs on its own (gui_lock.sh, one module at a time).

    PYTHONPATH=src;src/advanced/src;tests python -m unittest src/advanced/tests/test_advanced_page_logs76.py
"""
from __future__ import annotations

import copy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

import advancedcase as ac  # noqa: E402
from codex_auto_resume import l10n  # noqa: E402
from pagecase import CSC, POWERSHELL, PageCase, snapshot  # noqa: E402

ANCHOR = "window_anchor"
UPDATE = "idle_update_check"
POWER = "power_after_tasks"
# A capability whose only lines are the general "advanced <id>: a hook raised ..." one.
WITHOUT = "usage_meter"
LAST = "window_anchor_last"


def with_last(reply, last):
    made = copy.deepcopy(reply)
    made["status"]["advanced"][ANCHOR] = {"started_at": None, "fixed_at": None}
    if last is not None:
        made["status"]["advanced"][LAST] = last
    return made


def with_power(reply, result, action="sleep"):
    made = copy.deepcopy(reply)
    made["status"]["power_action"] = {"armed": None, "shown": None,
                                      "last": {"action": action, "result": result, "at": ac.NOW - 60}}
    return made


def tasks(*threads):
    return {"ok": True, "result": {"done": True, "refusal": None, "armed": None,
                                   "running": [{"thread_id": thread, "name": thread} for thread in threads]}}


def said(texts, sentence):
    """The texts of `texts` that say `sentence` with its {time} filled in, whatever the time."""
    head, _, tail = sentence.partition("{time}")
    return [text for text in texts if isinstance(text, str) and text.startswith(head) and text.endswith(tail)]


def every_text(look):
    return [text for card in look["cards"] for text in card]


@unittest.skipUnless(CSC.is_file() and POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class PageTests(PageCase):
    @classmethod
    def scenario_anchor(cls, bridge):
        """On: a start whose window started, with its tokens; one that ended with an error, with none reported; one whose
        request has not ended; a status without the key; then View logs... pressed."""
        cls.watched(bridge, ANCHOR, state="armed")
        script = cls.opening(bridge, "en")
        reply = snapshot(on=1)
        steps = [{"do": "snapshot", "reply": with_last(reply, {"at": ac.NOW - 600, "result": "fixed", "input_tokens": 987,
                                                               "output_tokens": 65})},
                 {"do": "show"}, {"do": "choose", "id": ANCHOR}, {"do": "look"},
                 {"do": "snapshot", "reply": with_last(reply, {"at": ac.NOW - 600, "result": "failed", "input_tokens": None,
                                                               "output_tokens": None})},
                 {"do": "look"},
                 {"do": "snapshot", "reply": with_last(reply, {"at": ac.NOW - 60, "result": None, "input_tokens": None,
                                                               "output_tokens": None})},
                 {"do": "look"},
                 {"do": "snapshot", "reply": with_last(reply, None)},
                 {"do": "look"},
                 {"do": "logs"}]
        return "en", {"script": script, "steps": steps}, {"words": script["advanced-words"][0]["result"]["words"]}

    @classmethod
    def scenario_update(cls, bridge):
        """The weekly update check, off: its View logs... is there all the same, its lines staying in the log."""
        script = cls.opening(bridge, "en")
        steps = [{"do": "snapshot", "reply": snapshot()}, {"do": "show"}, {"do": "choose", "id": UPDATE}, {"do": "look"},
                 {"do": "logs"}]
        return "en", {"script": script, "steps": steps}, {"words": script["advanced-words"][0]["result"]["words"]}

    @classmethod
    def scenario_tasks(cls, bridge):
        """On, nothing armed: the last end not met, then done (Korean, both editions' words), then View logs..."""
        cls.watched(bridge, POWER, state="armed")
        script = cls.opening(bridge, "ko")
        script["advanced-power-tasks"] = [tasks("a")] * 6
        reply = snapshot(on=1)
        steps = [{"do": "snapshot", "reply": with_power(reply, "not_met")}, {"do": "show"}, {"do": "choose", "id": POWER},
                 {"do": "look"},
                 {"do": "snapshot", "reply": with_power(reply, "done", "shut_down")}, {"do": "look"},
                 {"do": "logs"}]
        return "ko", {"script": script, "steps": steps}, {"words": script["advanced-words"][0]["result"]["words"]}

    @classmethod
    def scenario_without(cls, bridge):
        """A feature with no lines of its own: no View logs..., and pressing it cannot be done."""
        script = cls.opening(bridge, "en")
        steps = [{"do": "snapshot", "reply": snapshot()}, {"do": "show"}, {"do": "choose", "id": WITHOUT}, {"do": "look"},
                 {"do": "logs"}]
        return "en", {"script": script, "steps": steps}, {}

    # ------------------------------------------------------------------ item 2

    def test_the_anchor_says_its_last_start_and_the_tokens_codex_reported(self):
        """Fails with AnchorLastText's line taken out of BuildAnchorLine, or with the tokens said without both counts."""
        result, expected = self.of("scenario_anchor")
        words = expected["words"]
        head = result["looks"][0]["cards"][0]
        tokens = words["page.anchor.last.tokens"].replace("{input}", "987").replace("{output}", "65")
        found = said(head, words["page.anchor.last.fixed"] + " " + tokens)
        self.assertEqual(len(found), 1, head)

    def test_each_end_is_said_in_its_own_words_and_tokens_only_where_reported(self):
        result, expected = self.of("scenario_anchor")
        words = expected["words"]
        failed, started = result["looks"][1]["cards"][0], result["looks"][2]["cards"][0]
        self.assertEqual(len(said(failed, words["page.anchor.last.failed"])), 1, failed)
        self.assertFalse([text for text in failed if "987" in str(text)])
        self.assertEqual(len(said(started, words["page.anchor.last.started"])), 1, started)
        self.assertFalse(said(started, words["page.anchor.last.failed"]))

    def test_a_status_without_the_key_says_nothing_of_a_last_start(self):
        """An older core, or no start yet: no line - and the tag's own lines are untouched."""
        result, expected = self.of("scenario_anchor")
        head_words = expected["words"]["page.anchor.last.started"].partition("{time}")[0]
        self.assertFalse([text for text in result["looks"][3]["cards"][0] if str(text).startswith(head_words)])

    def test_the_tasks_card_says_how_the_shared_record_last_ended(self):
        """Fails with AddPowerTasksLast's calls removed, or with not_met said in the Settings card's recovery words."""
        result, expected = self.of("scenario_tasks")
        core = l10n.catalog("ko")
        not_met, done = every_text(result["looks"][0]), every_text(result["looks"][1])
        self.assertEqual(len(said(not_met, expected["words"]["page.powertasks.last.not_met"])), 1, not_met)
        self.assertFalse(said(not_met, core["power.last.not_met"]))
        self.assertEqual(len(said(done, core["power.last.done.shut_down"])), 1, done)

    # ------------------------------------------------------------------ item 3

    def test_view_logs_asks_for_each_features_own_words(self):
        """Fails with LogWordsOf's words changed or a feature's entry taken out."""
        english, korean = l10n.catalog("en"), l10n.catalog("ko")
        for scenario, words, catalog in (("scenario_anchor", "window anchor", english),
                                         ("scenario_update", "weekly update check", english),
                                         ("scenario_tasks", "power action", korean)):
            with self.subTest(scenario):
                result, _ = self.of(scenario)
                self.assertEqual(result["logs_asked"], words)
                self.assertNotIn("logs", result["disabled"])
                self.assertTrue(result["looks"][-1]["logs"].startswith(catalog["logs.view"] + " | "))

    def test_the_button_names_its_feature_for_a_screen_reader(self):
        result, expected = self.of("scenario_update")
        self.assertEqual(result["looks"][-1]["logs"],
                         l10n.catalog("en")["logs.view"] + " | " + expected["words"]["name." + UPDATE])

    def test_a_feature_without_lines_of_its_own_has_none(self):
        result, _ = self.of("scenario_without")
        self.assertIsNone(result["looks"][-1]["logs"])
        self.assertIn("logs", result["disabled"])
        self.assertIsNone(result["logs_asked"])


if __name__ == "__main__":
    unittest.main()
