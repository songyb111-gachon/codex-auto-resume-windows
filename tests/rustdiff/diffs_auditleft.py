"""Additional changes from the reference,
each shown on both sides as an INTENDED case of intended.json.

* O4WordsDiff - the bridge's `strings` in every shipped language: Rust's catalog is v0.6.26's with one key more,
  `power.unavailable.no_power_action` (the Dashboard's line while CAR_NO_POWER_ACTION is set), laid in right after
  `power.unavailable.privilege`; each language's sentence is a case `word <locale> <key>` (reference null) and is the
  sentence the Python's catalog of this tree has; everything else of the answer - every other key, its order, the bytes
  - is the reference's but for the beta's catalog words (nu13.ADDED, the Compatible sentence) and the three other words
  moved from car-words' beta.rs into every catalog (nu13.MOVED), the installer's words (nu13.SETUP) and the
  Korean Checked sentence (nu13.MAKER) and the saved reset's sentence (nu13.WEEKLY),
  judged by nu13.settle under `strings <locale> [nu13]`, `[catjson]`, `[setup]`, `[makerword]` and `[resetname]`. Every other bridge stream takes exactly the O4 bytes out
  (intended.without_added_words).

Run by run.py; never by the lanes' discovery.
"""
from __future__ import annotations

import json

from rustdiff import bridgeworld as bw
from rustdiff import core, intended, nu13
from rustdiff.diffs import RECORD
from rustdiff.gen_catalogs import HEADING_WORDS
from rustdiff.diffs_bridge import BridgeBase, lines, request

ROOT = core.ROOT
LOCALES = ("en", "ko", "ja", "zh-CN", "zh-TW", "es", "de", "fr", "pt-BR", "ru", "it", "tr", "pl", "uk", "vi", "id", "ar",
           "he", "fa", "cs", "hu", "th")
O4_KEY = "power.unavailable.no_power_action"


def this_trees_catalog(locale: str) -> dict:
    """The Python's catalog of this tree (src/codex_auto_resume/locales), which the Rust words must say the same as."""
    return json.loads((ROOT / "src" / "codex_auto_resume" / "locales" / (locale + ".json")).read_text(encoding="utf-8"))


class O4WordsDiff(BridgeBase):
    def ask(self, locale: str):
        """`strings` asked of both sides in `locale`: (reference bytes, Rust bytes)."""
        out = []
        world = {"environ": {"CODEX_AUTO_RESUME_LANG": locale}}
        for side in ("reference", "rust"):
            target = self.workspace("golden")
            asked_world = bw.world_for(target, **world)
            stream = lines(request("strings", ident=1))
            if side == "reference":
                code, said, stderr = bw.ask_reference(target / "home", asked_world, stdin=stream)
            else:
                code, said = bw.ask_rust(self.harness, target / "home", asked_world, stdin=stream)
                stderr = b""
            self.assertEqual(code, 0, "%s %s: %r" % (side, locale, stderr[-600:]))
            out.append(said)
        return out

    def test_the_strings_answer_in_every_language(self):
        for locale in LOCALES:
            with self.subTest(locale=locale):
                expected, actual = self.ask(locale)
                theirs = json.loads(expected.decode("utf-8"))["reply"]
                mine = json.loads(actual.decode("utf-8"))["reply"]
                self.assertEqual(theirs.get("language"), locale)
                self.assertEqual(mine.get("language"), locale)
                said = mine["strings"].get(O4_KEY)
                found = intended.held(self, "word %s %s" % (locale, O4_KEY), theirs["strings"].get(O4_KEY), said)
                self.assertEqual(found, "INTENDED")
                self.assertEqual(said, this_trees_catalog(locale)[O4_KEY], "the Python's catalog says the same")
                keys = list(mine["strings"])
                self.assertEqual(keys[keys.index(O4_KEY) - 1], "power.unavailable.privilege", "right after it")
                # Every other key, in order, and the bytes, are the reference's - but for the beta's eight keys and its
                # Compatible sentence and the words moved into the catalogs, which the strings carry
                # as every catalog key: nu13.settle judges those bytes (intended.json NU13-meaning-compatible-auditleft,
                # catjson-moved-words-auditleft-*), and anything else left over fails here.
                newest = "logs.newest_first"
                self.assertEqual(keys[keys.index("logs.shown") + 1], newest)
                self.assertEqual(mine["strings"][newest], this_trees_catalog(locale)[newest])
                intended.held(self, "newest first " + locale, theirs["strings"].get(newest), mine["strings"][newest])
                order = [key for key in keys if key in HEADING_WORDS]
                self.assertEqual(order, list(HEADING_WORDS))
                self.assertEqual(keys[keys.index(order[0]):keys.index("edition.standard")], order)
                intended.held(self, "heading order " + locale,
                              [theirs["strings"].get(k) for k in order], [mine["strings"][k] for k in order])
                start = keys.index("compat.route.meaning") + 1
                self.assertEqual(keys[start:start + len(nu13.READ_WORDS)], list(nu13.READ_WORDS))
                for key in nu13.READ_WORDS:
                    self.assertEqual(mine["strings"][key], this_trees_catalog(locale)[key])
                for key in nu13.LONG_HISTORY:
                    self.assertEqual(keys[keys.index(key) - 1], "why.projection_table_missing")
                    self.assertEqual(mine["strings"][key], this_trees_catalog(locale)[key])
                    intended.held(self, "long history " + locale, theirs["strings"].get(key), mine["strings"][key])
                # The added setting's label and help and the two words about messages, each before the word this tree's catalog has next.
                ours = this_trees_catalog(locale)
                # Every translation overlays English without moving its keys.
                spoken = list(this_trees_catalog("en"))
                for key in nu13.AGENT_WORDS + nu13.MESSAGE_WORDS:
                    self.assertEqual(mine["strings"][key], ours[key])
                    self.assertEqual(keys[keys.index(key) + 1], spoken[spoken.index(key) + 1])
                beside = ((O4_KEY,) + nu13.SORT + nu13.ADDED + nu13.MOVED + nu13.SETUP + nu13.HISTORY
                          + nu13.LOGS76 + nu13.MEMNOW + nu13.READ_WORDS + nu13.AGENT_WORDS + nu13.LONG_HISTORY + nu13.MESSAGE_WORDS)
                rest = {key: value for key, value in mine["strings"].items() if key not in beside}
                self.assertEqual(list(rest), list(theirs["strings"]))
                # The Compatible sentence, the saved reset's (resetname) and, in Korean, the Checked one (makerword)
                # are judged by nu13.settle; the values v0.6.29's review changed (l10n) the reference speaks too.
                changed = (nu13.CHANGED, nu13.WEEKLY) + ((nu13.MAKER,) if locale == "ko" else ())
                self.assertEqual({key: value for key, value in rest.items() if key not in changed},
                                 {key: value for key, value in theirs["strings"].items() if key not in changed})
                self.assertTrue(nu13.settle(self, "strings %s" % locale, expected, intended.without_added_words(actual)),
                                "%s: beside the O4 line only NU13's words and the moved words differ" % locale)
        RECORD.append("auditleft O4: the strings answer in %d languages is v0.6.26's with the turned-off line laid in"
                      % len(LOCALES))

