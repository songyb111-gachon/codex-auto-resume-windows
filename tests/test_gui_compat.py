"""The bridge's registry views and the native compatibility card.

The mounted card tests in car-window/src/compat cover the visible report,
callouts and live result lifetime. Keep the independent registry fixture here.
"""
from pathlib import Path
import re
import sys
import unittest

import current_words
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))
sys.path.insert(0, str(ROOT / "tests"))

from codex_auto_resume import compat, control, controlcli, l10n  # noqa: E402

ENGLISH = current_words.read("en")
CRATES = ROOT / "src/rust/crates"
WINDOW = CRATES / "car-window/src"


class RefreshRouteTests(unittest.TestCase):
    def test_the_only_refresh_is_an_explicit_button_action_on_the_one_shot_bridge(self):
        page = (WINDOW / "diagnostics.rs").read_text(encoding="utf-8")
        self.assertEqual(page.count("self.compat.refresh("), 1)
        self.assertRegex(page, r'Message::Press\("diag.compat_refresh"\) => \{\s*if self.compat.refresh\(')
        self.assertIn('Message::Reply("compat-refresh", a) => self.compat.finish(', page)
        self.assertIn("self.reads.get(v.data, Read::Compatibility)", page)
        source = (WINDOW / "compat.rs").read_text(encoding="utf-8")
        self.assertEqual(source.count('Call::read("compat-refresh")'), 1)
        self.assertRegex(source, r'mode: Mode::Once,\s*\.\.Call::read\("compat-refresh"\)\s*\},\s*Work::Action,')
        bridge = (WINDOW / "bridge.rs").read_text(encoding="utf-8")
        self.assertRegex(bridge, r"if w.call.mode == Mode::Once \{\s*self.once\(w, 180\);\s*continue;")

    def test_only_a_refresh_in_an_update_check_can_request_a_live_report(self):
        maintenance = (WINDOW / "maintenance.rs").read_text(encoding="utf-8")
        self.assertEqual(maintenance.count('Call::read("compatibility")'), 1)
        start = maintenance.index('s.starts_with("refreshed ")')
        end = maintenance.index('..Call::read("compatibility")')
        self.assertIn("return self.finish(result, None, w, compat, reads, out)", maintenance[start:end])
        self.assertIn('argument: r#"{"live":true}"#.into()', maintenance[start:end])
        self.assertIn("mode: Mode::Once", maintenance[start:end])
        self.assertIn("compat.after_check(w, line, live)", maintenance)
        bootstrap = (WINDOW / "bootstrap.rs").read_text(encoding="utf-8")
        self.assertIn('Some("-CheckOnly") => 120', bootstrap)

    def test_live_report_expiry_matches_the_registry(self):
        source = (WINDOW / "compat.rs").read_text(encoding="utf-8")
        self.assertEqual(compat.REPORT_MAX_AGE, 4500)
        self.assertIn("!(0.0..4500.).contains(&(now - at))", source)
        self.assertIn("self.received.elapsed().as_secs() >= 4500", source)

    def test_each_notice_is_one_branded_callout_and_a_missing_list_takes_no_space(self):
        card = (WINDOW / "compat/card.rs").read_text(encoding="utf-8")
        self.assertIn('rows::card(v, parent, "compat.title")', card)
        self.assertIn("let notices = std::array::from_fn", card)
        self.assertIn('Some(Box::new(Callout::new("")))', card)
        self.assertIn("v.tree.show(holder, i < r.notices.len())", card)
        self.assertIn("v.tree.show(self.lists, !r.parts.is_empty())", card)
        self.assertIn("Kind::Pairs", card)
        callout = (CRATES / "car-ui/src/callout.rs").read_text(encoding="utf-8")
        self.assertIn('LAYOUT.at("callout_pad")', callout)
        self.assertIn("x + badge + gap", callout)
        self.assertIn("Some(skin.colour(Token::Ink))", callout)
        self.assertIn("Token::AccentSoft", callout)
        self.assertIn("+ 2. * top", callout)


class WordsTests(unittest.TestCase):
    def test_every_key_the_card_names_is_english(self):
        source = "\n".join((WINDOW / "compat" / name).read_text(encoding="utf-8")
                           for name in ("card.rs", "model.rs", "gates.rs"))
        keys = set(re.findall(r'"((?:compat|diag\.compat)[a-z0-9_.]+)"', source))
        # These names identify controls or prefixes, never standalone labels.
        keys -= {"compat.left", "compat.right", "compat.legend", "compat.note", "compat.local", "compat.reported"}
        self.assertGreater(len(keys), 20)
        self.assertEqual(sorted(keys.difference(ENGLISH)), [])

    def test_every_refusal_the_validator_can_give_has_plain_words(self):
        model = (WINDOW / "compat/model.rs").read_text(encoding="utf-8")
        refusal = model.split('"refused" => {', 1)[1].split('w.field("diag.compat_refused"', 1)[0]
        named = {code for group in re.findall(r"Some\(([^)]+)\)", refusal)
                 for code in re.findall(r'"([a-z_]+)"', group)}
        self.assertEqual(named, {"from_the_future", "from_newer_product", "rollback", "unreadable",
                                 "not_a_json_file", "write_failed"})
        self.assertLessEqual(named, compat.IMPORT_REASONS)
        self.assertIn('_ => "invalid"', refusal)
        for key in ("compat.refused.invalid", "compat.refused.future", "compat.refused.newer",
                    "compat.refused.rollback", "compat.refused.unreadable", "compat.refused.not_saved"):
            self.assertIn(key, ENGLISH)
        self.assertIn("{code}", ENGLISH["diag.compat_refused"])
        self.assertIn("{reason}", ENGLISH["diag.compat_refused"])


    def test_every_value_those_keys_are_built_from_has_words_in_every_language(self):
        keys = ["compat.state." + state for state in compat.STATES]
        keys += ["compat.meaning." + state for state in compat.STATES]
        keys += ["compat.capability." + name for name in compat.CAPABILITIES]
        keys += ["compat.status." + status for status in compat.VIEW_STATUSES if status != "ok"]
        keys += ["compat.cache." + state for state in ("expired", "from_the_future", "rejected", "superseded",
                                                       "from_newer_product")]
        keys += ["compat.source." + source for source in compat.DATA_SOURCES]
        for locale in l10n.LOCALES:
            table = current_words.read(locale)
            for key in keys:
                with self.subTest(locale=locale, key=key):
                    self.assertTrue(table.get(key, "").strip())
        # The cache states the card names are every one that is neither absent nor in force as it is.
        self.assertEqual(set(compat.CACHE_STATES) - {"absent", "ok"},
                         {"expired", "from_the_future", "rejected", "superseded", "from_newer_product"})

    def test_unavailable_blames_nobody_it_cannot_name(self):
        """`unavailable` is the answer for a network that did not answer, but also for an update check whose time ran
        out after github.com had answered, an installation with no validator, and a refresh that took too long
        (scripts/bootstrap.ps1, compatio.run_refresh). Said in words that are true of all of them."""
        for locale in l10n.LOCALES:
            with self.subTest(locale):
                said = current_words.read(locale)["diag.compat_unavailable"]
                self.assertNotIn("GitHub", said)
        self.assertEqual(ENGLISH["diag.compat_unavailable"], "The compatibility data could not be fetched, so nothing was changed.")


class CardTests(unittest.TestCase):
    @classmethod
    def views(cls) -> dict:
        """The views the bridge's `compatibility` command gives for the registry's hermetic fixture: before the
        watcher wrote a report, and after."""
        from test_compat_characterization import FakeCodex, Fixture
        from codex_auto_resume.compat import reported
        import frozen_registry
        case = unittest.TestCase()
        # What others report is read from the frozen counts, which name no report of this fixture's Codex: the card
        # says "none yet" whatever reports are filed later (tests/frozen_registry.py).
        guard = patch.object(reported, "BUNDLED", frozen_registry.REPORTED)
        guard.start()
        case.addCleanup(guard.stop)
        try:
            fixture = Fixture(case, codex=FakeCodex(version="codex-cli 0.155.0"))
            ctl = control.Control(fixture.paths)
            with patch.object(control.Control, "watcher_running", return_value=True), \
                 patch.object(control.Control, "startup_enabled", return_value=False):
                absent = controlcli.dispatch(ctl, "compatibility", {})["compatibility"]
                fixture.backend()
                ok = controlcli.dispatch(ctl, "compatibility", {})["compatibility"]
        finally:
            case.doCleanups()
        return {"absent": absent, "ok": ok}

    def test_the_bridge_views_are_what_the_card_is_given(self):
        views = self.views()
        self.assertEqual((views["absent"]["status"], views["ok"]["status"]), ("absent", "ok"))
        self.assertEqual(views["ok"]["overall"], "structurally_compatible")
