"""The panel's script that ships (src/rust/crates/car-control/assets/panel.js), run in Node as the page's own tests run it.

The page's tests - test_mcpui_v063 to v065, test_mcp_sidepanel, test_mcpui_compat and the rest - read the script of
v0.6.26's Python package, which is the frozen reference. v0.6.29 changed the shipped one: it says and saves what is true.
So every one of those test classes that runs the script runs here again on the shipped script (`AGAIN`), with the four
tests that v0.6.29 means to answer otherwise written as they are answered now, and the new behaviour has its own tests:

* **Save** sends what the person changed on this page. A page Codex kept for days shows old settings, and until v0.6.29
  Save sent them all back, undoing whatever was changed elsewhere since. The answer is drawn: what stands now.
* **The keyboard** stays where the person was when what they pressed draws the page anew, and a row's question takes it.
* **A list that could not be read** is said, and **a refused result** is no state to draw a page of.
"""
from __future__ import annotations

import importlib
import json
from pathlib import Path
import shutil
import sys
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
for folder in (ROOT / "tests", ROOT / "src"):
    if str(folder) not in sys.path:
        sys.path.insert(0, str(folder))

from codex_auto_resume import l10n, mcpserver, reasons  # noqa: E402
from codex_auto_resume.mcp import panel as mcpui  # noqa: E402
from rustdiff import panelscript  # noqa: E402
import test_mcp_sidepanel as sidepanel  # noqa: E402
import test_mcpui_v063 as v063  # noqa: E402
import test_mcpui_v064 as v064  # noqa: E402
from codex_auto_resume import settings as policy  # noqa: E402
from test_mcpui_v064 import run_page, say, snapshot  # noqa: E402

NODE = shutil.which("node")
ENGLISH, KOREAN = l10n.catalog("en"), l10n.catalog("ko")
ROW = "car-row-" + "a" * 64
SCRIPT = patch.object(mcpui, "_SCRIPT", panelscript.read(panelscript.SHIPPED))


def setUpModule():
    SCRIPT.start()


def tearDownModule():
    SCRIPT.stop()


# ------------------------------------------------------------------------------ the page's own tests, on this script
AGAIN = {
    "test_mcpui_v063": ("CustomTextBoundaryTests", "RequestShapeTests", "ThreadSwitchTests", "ActivityTests",
                        "CatalogTests", "StyleTests", "StatusLightTests", "HeroLightTests", "LightPhaseTests"),
    "test_mcpui_v064": ("ControlKindTests", "ThemeTests", "ServedThemeTests", "ServedLanguageTests", "LanguageTests",
                        "ChangedElsewhereTests", "PinnedControlMarkupTests", "LightClockTests"),
    "test_mcpui_v065": ("ComboMarkupTests", "ComboKeyboardTests", "ComboPointerTests", "ComboPageTests",
                        "ComboPlacementTests", "ConfirmedSwitchTests", "ScriptTests", "PageLanguageTests"),
    "test_mcp_sidepanel": ("BesideButtonTests", "LateResultTests", "ReadAgainTests"),
    "test_mcpui_compat": ("CardTests", "FromTheServerTests", "NoRefreshTests"),
    "test_mcpui_designs": ("ApplyDesignTests",),
    "test_start_with_codex": ("StartWatcherFromCodexTests", "PanelOffTests"),
}
FALLBACKS = importlib.import_module("test_panel_fallbacks")


def _one_check_box_saved(self):
    """v0.6.29: the one box that was changed is sent, and nothing else the page shows."""
    observed = run_page("""
      var box = ROOT_NODE.all(function (n) { return n.className === 'check'; })[0];
      box.checked = !box.checked;
      box.fire('change');
      var primary = saveButton().className;
      saveButton().onclick();
      await settle();
      """ + say("{primary: primary, calls: CALLS.filter(function (c) { return c[0] === 'update_settings'; })}"))
    self.assertEqual(observed["primary"], "primary")
    self.assertEqual(observed["calls"], [["update_settings", {"recover_" + reasons.RECOVERABLE[0]: False}]])


def _language_and_theme_left_alone(self):
    """v0.6.29: as every other setting changed elsewhere is; the page then speaks and shows what is stored."""
    observed = run_page(self.ELSEWHERE + """
      var box = ROOT_NODE.all(function (n) { return n.className === 'check'; })[0];
      box.checked = !box.checked;
      box.fire('change');
      saveButton().onclick();
      await settle();
      var sent = CALLS.filter(function (c) { return c[0] === 'update_settings'; }).map(function (c) { return c[1]; });
      """ + say("{sent: sent, stored: window.__STORED__, locale: LOCALE,"
                " stamp: document.documentElement.getAttribute('data-theme'),"
                " theme: byId('car-theme').value, language: byId('car-interface_language').value,"
                " primary: saveButton().className, note: footerNote().textContent}"))
    self.assertEqual(observed["sent"], [{"recover_" + reasons.RECOVERABLE[0]: False}])
    self.assertEqual((observed["stored"]["theme"], observed["stored"]["interface_language"]), ("dark", "ko"))
    self.assertEqual((observed["stamp"], observed["theme"], observed["language"], observed["locale"]),
                     ("dark", "dark", "ko", "ko"))
    self.assertEqual((observed["primary"], observed["note"]), ("", KOREAN["panel.saved"]))


def _everything_unchanged_left_out(self):
    """v0.6.29: whatever nobody touched on this page, or put back; a setting the page has no old value of is sent once
    somebody touched it."""
    observed = v063.run_javascript(["has", "unedited"], say(
        "[unedited({theme: 'system', notifications: true, retry_wait_1: '30s'},"
        " {theme: 'system', notifications: true, retry_wait_1: '30s'}, {}),"
        " unedited({theme: 'dark', notifications: false}, {theme: 'system', notifications: true}, {theme: 'dark'}),"
        " unedited({theme: 'system'}, {theme: 'system'}, {theme: 'system'}), unedited({theme: 'dark'}, {}, {theme: 'dark'}),"
        " unedited({}, {theme: 'system'}, {}), unedited({theme: 'dark'}, null, {theme: 'dark'})]"))
    self.assertEqual([sorted(names) for names in observed],
                     [["notifications", "retry_wait_1", "theme"], ["notifications"], ["theme"], [], [], []])


def _the_preview_and_the_tools(self):
    """v0.6.29: and get_status, which a Save with nothing changed reads what stands now by."""
    script = mcpui._SCRIPT
    self.assertEqual(script.count("'preview_recovery_message'"), 1)
    self.assertIn("callTool('preview_recovery_message', request)", v063.javascript_function("refreshPreview"))
    self.assertIn("var request = previewArguments(PREVIEW.reason, read);", v063.javascript_function("refreshPreview"))
    called = set(v063.re.findall(r"callTool\(\s*'([a-z_]+)'", script))
    called |= set(v063.re.findall(r"'([a-z_]+_conversation_recovery|[a-z]+_auto_recovery)'", script))
    self.assertEqual(called, {"update_settings", "preview_recovery_message", "start_watcher", "list_pending",
                              "pause_auto_recovery", "resume_auto_recovery", "enable_conversation_recovery",
                              "disable_conversation_recovery", "open_settings", "get_status"})


ANSWERED_NOW = {
    ("ControlKindTests", "test_a_check_box_saves_like_any_other_choice"): _one_check_box_saved,
    ("ChangedElsewhereTests", "test_saving_something_else_leaves_a_language_and_theme_changed_elsewhere_alone"):
        _language_and_theme_left_alone,
    ("ChangedElsewhereTests", "test_only_the_language_and_theme_are_left_out_when_unchanged"):
        _everything_unchanged_left_out,
    ("CustomTextBoundaryTests", "test_the_preview_is_asked_from_one_place_with_the_built_request"):
        _the_preview_and_the_tools,
}


def _again():
    left = dict(ANSWERED_NOW)
    for module, names in AGAIN.items():
        found = importlib.import_module(module)
        for name in names:
            case = getattr(found, name)
            now = {}
            for of, test in list(left):
                if of == name:
                    if not hasattr(case, test):
                        raise AssertionError("%s has no %s" % (name, test))
                    now[test] = left.pop((of, test))
            made = "Shipped" + module[len("test_"):].title().replace("_", "") + name
            globals()[made] = type(made, (case,), dict(now, __module__=__name__))
    if left:
        raise AssertionError("no class runs %s" % sorted(left))


_again()


class ScriptPiecesTests(unittest.TestCase):
    def test_the_script_differs_from_the_references_only_in_the_pieces_named(self):
        self.assertEqual(panelscript.check(), [])

    def test_a_piece_that_moves_unnamed_or_is_named_for_nothing_is_found(self):
        shipped = panelscript.read(panelscript.SHIPPED)
        self.assertEqual(panelscript.check(shipped.replace("return parsedOutput", "return  parsedOutput")), [])
        moved = shipped.replace("function due(row, now) {", "function due(row, now) {\n  row = row;")
        self.assertEqual(panelscript.check(moved), ["function due differs and is not named in CHANGED"])
        self.assertIn("function regain is named in CHANGED and does not differ", panelscript.check(
            panelscript.read(panelscript.REFERENCE)))


class FallbackTests(unittest.TestCase):
    def test_every_literal_fallback_is_the_english_catalogs_sentence(self):
        with patch.object(FALLBACKS, "PANEL", panelscript.SHIPPED):
            result = unittest.TestResult()
            unittest.defaultTestLoader.loadTestsFromModule(FALLBACKS).run(result)
        self.assertGreater(result.testsRun, 0)
        self.assertEqual([text for _, text in result.failures + result.errors], [])


# --------------------------------------------------------------------------------------------------- Save
# What the Dashboard, the command line or a model changed after this page was drawn; and get_status answered with it.
ELSEWHERE = """
  var CHANGED = {observe_only: true, recover_timeout: false, default_tier: 'ask_first', quiet_hours_start: '23:00',
                 quiet_hours_end: '07:00'};
  window.__STORED__ = Object.assign({}, window.__STORED__, CHANGED);
  var asked = HOST.callTool;
  HOST.callTool = function (name, args) {
    if (name !== 'get_status') return asked(name, args);
    CALLS.push([name, args]);
    return Promise.resolve({structuredContent: {settings: Object.assign({}, window.__STORED__)}});
  };
  function calls(name) { return CALLS.filter(function (c) { return c[0] === name; }).map(function (c) { return c[1]; }); }
  function kept() {
    return Object.keys(CHANGED).filter(function (name) { return window.__STORED__[name] !== CHANGED[name]; });
  }
  function choose(id, value) {
    var node = byId(id);
    if (typeof value === 'boolean') node.checked = value; else node.value = value;
    node.fire(node.type === 'number' ? 'input' : 'change');
  }
"""
SHOWS = ("[byId('car-observe_only').checked, byId('car-recover_timeout').checked, byId('car-default_tier').value,"
         " byId('car-quiet_hours_start').value]")
STANDS = [True, False, "ask_first", "23:00"]


@unittest.skipUnless(NODE, "needs Node to run the panel's own code")
class SaveOnAnOldPageTests(unittest.TestCase):
    def test_a_save_changes_what_was_changed_here_and_shows_what_stands_now(self):
        seen = run_page(ELSEWHERE + """var before = %s; choose('car-max_recovery_attempts', 2);
            saveButton().onclick(); await settle();""" % SHOWS
                        + say("{sent: calls('update_settings'), undone: kept(), before: before, shows: %s,"
                              " note: footerNote().textContent, primary: saveButton().className, draft: DRAFT}" % SHOWS))
        self.assertEqual(seen["sent"], [{"max_recovery_attempts": 2}])
        self.assertEqual(seen["undone"], [])
        self.assertNotEqual(seen["before"], STANDS)
        self.assertEqual(seen["shows"], STANDS)
        self.assertEqual((seen["note"], seen["primary"], seen["draft"]), (ENGLISH["panel.saved"], "", {}))

    def test_a_save_with_nothing_changed_sends_nothing_and_shows_what_stands_now(self):
        seen = run_page(ELSEWHERE + "saveButton().onclick(); await settle();"
                        + say("{sent: calls('update_settings'), read: calls('get_status'), undone: kept(), shows: %s,"
                              " note: footerNote().textContent, disabled: !!saveButton().disabled}" % SHOWS))
        self.assertEqual(seen, {"sent": [], "read": [{}], "undone": [], "shows": STANDS,
                                "note": ENGLISH["panel.saved"], "disabled": False})

    def test_a_setting_put_back_to_what_the_page_showed_is_not_sent(self):
        seen = run_page(ELSEWHERE + """choose('car-observe_only', true); choose('car-observe_only', false);
            choose('car-notify_result', false); saveButton().onclick(); await settle();"""
                        + say("{sent: calls('update_settings'), undone: kept(), draft: DRAFT, on: byId('car-observe_only').checked}"))
        self.assertEqual(seen, {"sent": [{"notify_result": False}], "undone": [], "draft": {}, "on": True})

    def test_a_setting_changed_here_wins_over_the_same_one_changed_elsewhere(self):
        seen = run_page(ELSEWHERE + "choose('car-default_tier', 'notify_only'); saveButton().onclick(); await settle();"
                        + say("{sent: calls('update_settings'), undone: kept(), tier: byId('car-default_tier').value}"))
        self.assertEqual(seen, {"sent": [{"default_tier": "notify_only"}], "undone": ["default_tier"],
                                "tier": "notify_only"})

    def test_a_choice_made_while_a_save_is_out_is_still_unsaved_and_goes_with_the_next(self):
        seen = run_page(ELSEWHERE + """choose('car-max_recovery_attempts', 2); saveButton().onclick();
            choose('car-notify_result', false); choose('car-max_recovery_attempts', 3); await settle();
            var between = {shows: byId('car-notify_result').checked, primary: saveButton().className};
            saveButton().onclick(); await settle();"""
                        + say("{sent: calls('update_settings'), between: between, draft: DRAFT, primary: saveButton().className}"))
        self.assertEqual(seen, {"sent": [{"max_recovery_attempts": 2}, {"max_recovery_attempts": 3, "notify_result": False}],
                                "between": {"shows": False, "primary": "primary"}, "draft": {}, "primary": ""})

    def test_a_refused_save_says_why_and_keeps_the_choice(self):
        seen = run_page(ELSEWHERE + """HOST.callTool = function () { return Promise.resolve(
              {isError: true, content: [], structuredContent: {error_code: 'store_unavailable'}}); };
            choose('car-notify_result', false); saveButton().onclick(); await settle();"""
                        + say("{note: footerNote().textContent, draft: DRAFT, primary: saveButton().className}"))
        self.assertEqual(seen["note"], ENGLISH["panel.not_saved"].format(reason=ENGLISH["error.store_unavailable"]))
        self.assertEqual((seen["draft"], seen["primary"]), ({"notify_result": False}, "primary"))


OUT = """
  var WAITING = [], ask = HOST.callTool;
  HOST.callTool = function (name, args) {
    if (name !== 'update_settings' && name !== 'get_status') return ask(name, args);
    return new Promise(function (resolve, reject) {
      WAITING.push({name: name, args: args, lost: function () { ask(name, args); reject(new Error('gone')); },
                    answer: function () { resolve(ask(name, args)); }});
    });
  };
  function redrawn() {
    var row = byId('%s'); row.checked = false; row.fire('change'); byId('%s-cancel').onclick();
  }
  function observing() {
    return {on: byId('car-observe_only').checked, stored: window.__STORED__.observe_only,
            save: [!!saveButton().disabled, saveButton().className], note: footerNote().textContent};
  }
""" % (ROW, ROW)


@unittest.skipUnless(NODE, "needs Node to run the panel's own code")
class OneSaveAtATimeTests(unittest.TestCase):
    def test_a_switch_turned_back_on_while_its_turning_off_is_saved_is_not_lost(self):
        seen = run_page(ELSEWHERE + OUT + """
            choose('car-observe_only', false); saveButton().onclick(); await settle(); redrawn();
            var out = observing(); choose('car-observe_only', true);
            if (!saveButton().disabled) saveButton().onclick();
            await settle(); while (WAITING.length) { WAITING.shift().answer(); await settle(); }
            var first = observing(); if (!saveButton().disabled) saveButton().onclick();
            await settle(); while (WAITING.length) { WAITING.shift().answer(); await settle(); }"""
                        + say("{out: out, first: first, last: observing(), draft: DRAFT}"), data=snapshot(observe_only=True))
        self.assertEqual(seen["out"]["save"][0], True)
        self.assertEqual(seen["out"]["note"], ENGLISH["panel.saving"])
        self.assertEqual((seen["first"]["on"], seen["first"]["save"]), (True, [False, "primary"]))
        self.assertEqual(seen["last"], {"on": True, "stored": True, "save": [False, ""], "note": ENGLISH["panel.saved"]})
        self.assertEqual(seen["draft"], {})

    def test_the_answer_is_said_on_the_page_drawn_meanwhile(self):
        for end, note, save in (("answer", ENGLISH["panel.saved"], [False, ""]),
                                ("lost", ENGLISH["panel.not_saved"].format(reason="gone"), [False, "primary"])):
            with self.subTest(end):
                seen = run_page(ELSEWHERE + OUT + "choose('car-notify_result', false); saveButton().onclick();"
                                " await settle(); redrawn(); WAITING.shift().%s(); await settle();" % end
                                + say("observing()"), data=snapshot(observe_only=True))
                self.assertEqual((seen["note"], seen["save"]), (note, save))

    def test_a_switch_put_back_after_a_save_nobody_answered_is_sent(self):
        """The Save may have been carried out all the same: what the page knew from before proves nothing of it."""
        seen = run_page(ELSEWHERE + OUT + """
            choose('car-observe_only', false); saveButton().onclick(); await settle(); WAITING.shift().lost(); await settle();
            var lost = observing(); choose('car-observe_only', true); var back = observing();
            saveButton().onclick(); await settle(); WAITING.shift().answer(); await settle();"""
                        + say("{lost: lost, back: back, last: observing()}"), data=snapshot(observe_only=True))
        self.assertEqual(seen["lost"]["stored"], False)
        self.assertEqual(seen["back"]["save"], [False, "primary"])
        self.assertEqual((seen["last"]["on"], seen["last"]["stored"], seen["last"]["save"]), (True, True, [False, ""]))


@unittest.skipUnless(NODE, "needs Node to run the panel's own code")
class NothingChosenTests(unittest.TestCase):
    def test_no_quiet_day_chosen_is_not_every_day_after_the_page_is_drawn_anew(self):
        seen = run_page(ELSEWHERE + """
            choose('car-quiet_hours_days', OWN_ITEM);
            ROOT_NODE.all(function (n) { return n.type === 'checkbox' && /^car-quiet_hours_days-own-/.test(n.id); })
              .forEach(function (n) { if (n.checked) choose(n.id, false); });
            var before = [byId('car-quiet_hours_days').value, EDITORS.quiet_hours_days()]; render();
            var after = [byId('car-quiet_hours_days').value, EDITORS.quiet_hours_days()], open = !byId('car-quiet_hours_days-own-mon').parentNode.parentNode.hidden;
            saveButton().onclick(); await settle();"""
                        + say("{before: before, after: after, open: open, sent: calls('update_settings')}"),
                        data=snapshot(quiet_hours_days="weekdays"))
        self.assertEqual(seen["before"], ["\x01own", ""])
        self.assertEqual(seen["after"], ["\x01own", ""])
        self.assertTrue(seen["open"])
        # As it was sent before the page was drawn anew: the store refuses it.
        self.assertEqual(seen["sent"], [{"quiet_hours_days": ""}])
        with self.assertRaises(Exception):
            policy.validate(dict(policy.defaults(), quiet_hours_days=""))


PREVIEWS = """
  var ASKED = [], text = 'first', other = HOST.callTool;
  HOST.callTool = function (name, args) {
    if (name !== 'preview_recovery_message') return other(name, args);
    var says = args.category + ': ' + text;
    return new Promise(function (resolve) {
      ASKED.push(function () { resolve({structuredContent: {preview: {text: says, source: 'global'}}}); });
    });
  };
  async function all() { await settle(); while (ASKED.length) { ASKED.shift()(); await settle(); } }
  function pick(reason) { byId('car-preview-reason').value = reason; byId('car-preview-reason').fire('change'); }
  function shows() { return PREVIEW.nodes.text.textContent; }
  PREVIEW.last = null; PREVIEW.asking = '';
"""


@unittest.skipUnless(NODE, "needs Node to run the panel's own code")
class PreviewTests(unittest.TestCase):
    def test_a_late_answer_does_not_replace_the_one_chosen_again(self):
        first, second = reasons.RECOVERABLE[:2]
        seen = run_page(PREVIEWS + "pick('%s'); await all(); var before = shows(); pick('%s'); pick('%s'); await all();"
                        " var late = shows(); pick('%s'); await all();" % (first, second, first, second)
                        + say("[before, late, shows(), PREVIEW.nodes.frame.getAttribute('aria-busy')]"))
        self.assertEqual(seen, [first + ": first", first + ": first", second + ": first", None])

    def test_words_changed_elsewhere_are_asked_for_again(self):
        first = reasons.RECOVERABLE[0]
        seen = run_page(PREVIEWS + """pick('%s'); await all(); var before = shows(); text = 'second';
            render(); await all(); var same = shows();
            var fresh = JSON.parse(JSON.stringify(DATA)); fresh.settings.custom_message = 'Other words';
            drawState(fresh); await all();""" % first + say("[before, same, shows()]"))
        self.assertEqual(seen, [first + ": first", first + ": first", first + ": second"])


@unittest.skipUnless(NODE, "needs Node to run the panel's own code")
class NumberShownTests(unittest.TestCase):
    def test_a_number_past_the_ceiling_is_shown_as_it_is_saved(self):
        import test_managed_ceiling as ceiling
        data = snapshot(max_recovery_attempts=2)
        data["schema"] = ceiling.managed_schema(max_recovery_attempts=4)
        seen = run_page(ELSEWHERE + """choose('car-max_recovery_attempts', '9'); byId('car-max_recovery_attempts').fire('change');
            var shows = Number(byId('car-max_recovery_attempts').value); saveButton().onclick(); await settle();"""
                        + say("{shows: shows, sent: calls('update_settings')}"), data=data)
        self.assertEqual(seen, {"shows": 4, "sent": [{"max_recovery_attempts": 4}]})

    def test_a_wait_over_an_hour_is_said_to_the_second(self):
        seen = run_page(say("[3600, 3601, 3659, 3661, 7200, 90000].map(duration)"))
        self.assertEqual(seen, ["1h", "1h 1s", "1h 59s", "1h 1m 1s", "2h", "25h"])


# --------------------------------------------------------------------------------------------------- the keyboard
# The keyboard as a browser keeps it: a control that is taken off the page, or disabled, loses it.
KEYBOARD = sidepanel.CONTROLS + r"""
var ON = null;
Object.defineProperty(document, 'activeElement', {
  get: function () { return ON && attached(ON) && !ON.disabled ? ON : null; },
  set: function (node) { ON = node; }
});
function at() { return document.activeElement ? document.activeElement.id : ''; }
var OTHER = {thread_id: '22222222-2222-7222-8222-222222222222', interruption_id: 'b'.repeat(64), code: 'waiting_reset',
             category: 'usage_limit', thread_enabled: true, overlays: [], name: 'another-project', eligible_at: null,
             recovery_attempts: 0};
var ANSWERS = {};
HOST.callTool = function (name, args) {
  CALLS.push([name, args]);
  if (!ANSWERS[name]) return new Promise(function () {});
  return Promise.resolve(ANSWERS[name](args));
};
function press(id) { var node = byId(id); node.focus(); node.onclick(); }
function turn(id) { var node = byId(id); node.focus(); node.checked = !node.checked; node.fire('change'); }
"""
REFUSED = "function () { return {isError: true, content: [], structuredContent: {error_code: 'store_unavailable'}}; }"


class PanelScrollTests(unittest.TestCase):
    def test_the_thumb_uses_the_card_in_light_and_remains_raised_in_dark(self):
        css = panelscript.read(panelscript.SHIPPED.with_suffix(".css"))
        reference = panelscript.read(panelscript.REFERENCE.with_suffix(".css"))
        self.assertEqual(panelscript.approve(reference), css)
        stream = json.dumps(json.dumps(reference)).encode()
        self.assertEqual(panelscript.approve(stream), json.dumps(json.dumps(css)).encode())
        self.assertEqual(panelscript.approve(json.dumps(reference)), json.dumps(css))
        thumb = css.split("::-webkit-scrollbar-thumb {", 1)[1].split("}", 1)[0]
        self.assertIn("background-color: light-dark(var(--card-ground), var(--raised));", thumb)
        with patch.object(sys, "path", [str(ROOT / "scripts/build"), *sys.path]):
            import make_screenshots
            self.assertIn(thumb, make_screenshots.panel_html(theme="light"))
        self.assertIn("background-clip: padding-box;", thumb)
        self.assertIn(".card { background: var(--card-ground); }", css)
        self.assertIn("color-scheme: light dark;", css)
        for scheme in ("light", "dark"):
            self.assertIn(':root[data-theme="%s"] { color-scheme: %s;' % (scheme, scheme), css)


@unittest.skipUnless(NODE, "needs Node to run the panel's own code")
class KeyboardTests(unittest.TestCase):
    def test_a_rows_question_takes_the_keyboard_and_names_itself(self):
        seen = run_page(KEYBOARD + "turn('%s');" % ROW + say(
            "(function () { var box = byId('%s-off').parentNode.parentNode; return {on: at(), role: box.getAttribute('role'),"
            " says: byId(box.getAttribute('aria-labelledby')).textContent}; })()" % ROW))
        self.assertEqual(seen, {"on": ROW + "-cancel", "role": "group",
                                "says": ENGLISH["confirm.thread_off"].format(name="example-project")})

    def test_cancelling_gives_it_back_to_the_rows_switch(self):
        seen = run_page(KEYBOARD + "turn('%s'); byId('%s-cancel').onclick();" % (ROW, ROW)
                        + say("{on: at(), asked: !!byId('%s-off')}" % ROW))
        self.assertEqual(seen, {"on": ROW, "asked": False})

    def test_turning_off_leaves_it_on_the_switch_or_goes_on_from_a_row_that_has_gone(self):
        two = snapshot()
        two["pending"].append(dict(two["pending"][0], interruption_id="b" * 64, name="another-project",
                                   thread_id="22222222-2222-7222-8222-222222222222"))
        for rows, on in (("DATA.pending", ROW), ("[OTHER]", "car-row-" + "b" * 64)):
            with self.subTest(rows=rows):
                seen = run_page(KEYBOARD + """
                    ANSWERS.disable_conversation_recovery = function (args) { return {structuredContent: {thread_id: args.thread_id}}; };
                    ANSWERS.list_pending = function () { return {structuredContent: {pending: %s}}; };
                    turn('%s'); press('%s-off'); await settle();""" % (rows, ROW, ROW)
                                + say("{on: at(), asked: !!byId('%s-off')}" % ROW), data=two)
                self.assertEqual(seen, {"on": on, "asked": False})

    def test_turning_on_leaves_it_on_the_switch(self):
        off = snapshot()
        off["pending"][0]["thread_enabled"] = False
        for answer in ("function (args) { return {structuredContent: {thread_id: args.thread_id, enabled: true}}; }", REFUSED):
            with self.subTest(answer=answer):
                seen = run_page(KEYBOARD + """ANSWERS.enable_conversation_recovery = %s;
                    ANSWERS.list_pending = function () { return {structuredContent: {pending: DATA.pending}}; };
                    turn('%s'); await settle();""" % (answer, ROW) + say("at()"), data=off)
                self.assertEqual(seen, ROW)

    def test_pausing_answered_or_refused_leaves_it_on_the_button(self):
        for answer in ("function () { return {structuredContent: {enabled: false}}; }", REFUSED):
            with self.subTest(answer=answer):
                seen = run_page(KEYBOARD + "ANSWERS.pause_auto_recovery = %s; press('car-pause'); var out = at();"
                                " await settle();" % answer + say("[out, at()]"))
                self.assertEqual(seen, ["", "car-pause"])

    def test_someone_who_went_on_meanwhile_is_left_where_they_went(self):
        seen = run_page(KEYBOARD + """ANSWERS.pause_auto_recovery = function () { return {structuredContent: {enabled: false}}; };
            press('car-pause'); byId('car-save').focus(); await settle();""" + say("at()"))
        self.assertEqual(seen, "car-save")

    def test_starting_the_watcher_goes_on_where_its_button_was_and_a_refusal_stays_on_it(self):
        stopped = snapshot()
        stopped["status"]["watcher_running"] = False
        for answer, on in (("function () { return {structuredContent: {state: 'running'}}; }", ROW), (REFUSED, "car-start")):
            with self.subTest(on=on):
                seen = run_page(KEYBOARD + "ANSWERS.start_watcher = %s; press('car-start'); await settle();" % answer
                                + say("at()"), data=stopped)
                self.assertEqual(seen, on)

    def test_a_start_a_pause_and_a_resume_read_the_rows_again(self):
        """Each waiting row says itself that no watcher runs, or that recovery is paused: confirming the one or the other
        reads the state again, once, so no row goes on saying what has just been undone. A state that could not be read
        leaves the answer that was confirmed."""
        def page(running, enabled, overlays):
            data = snapshot()
            data["status"].update(watcher_running=running, enabled=enabled)
            data["pending"][0]["overlays"] = overlays
            return data
        on = page(True, True, [])
        for tool, button, answer, before, after in (
                ("start_watcher", "car-start", {"state": "running"}, page(False, True, ["engine_unavailable"]), on),
                ("start_watcher", "car-start", {"state": "already-running"}, page(False, True, ["engine_unavailable"]), on),
                ("resume_auto_recovery", "car-pause", {"enabled": True}, page(True, False, ["paused"]), on),
                ("pause_auto_recovery", "car-pause", {"enabled": False}, on, page(True, False, ["paused"]))):
            script = (KEYBOARD + "ANSWERS.%s = function () { return {structuredContent: %s}; };" % (tool, json.dumps(answer))
                      + "ANSWERS.open_settings = %s; press('%s'); await settle();"
                      + say("{overlays: DATA.pending[0].overlays, state: HERO.state, light: HERO.light,"
                            " running: DATA.status.watcher_running, enabled: DATA.status.enabled,"
                            " reads: CALLS.filter(function (c) { return c[0] === 'open_settings'; }).length}"))
            with self.subTest(tool=tool, answer=answer):
                seen = run_page(script % ("function () { return {structuredContent: %s}; }" % json.dumps(after), button),
                                data=before)
                paused = not after["status"]["enabled"]
                self.assertEqual(seen["overlays"], after["pending"][0]["overlays"])
                self.assertEqual((seen["running"], seen["enabled"], seen["reads"]), (True, not paused, 1))
                self.assertEqual(seen["state"] == "attention", False)
                self.assertNotEqual(seen["light"], "attention" if paused else "idle")
                seen = run_page(script % (REFUSED, button), data=before)
                self.assertEqual((seen["running"], seen["enabled"], seen["reads"]), (True, not paused, 1))

    def test_a_save_leaves_it_on_save_drawn_anew_or_not(self):
        for stored in ("{}", "{observe_only: true}"):
            with self.subTest(stored=stored):
                seen = run_page(KEYBOARD + """ANSWERS.update_settings = function (args) {
                      return {structuredContent: {settings: Object.assign({}, DATA.settings, %s, args)}}; };
                    byId('car-notify_result').checked = false; byId('car-notify_result').fire('change');
                    press('car-save'); await settle();""" % stored
                                + say("[at(), byId('car-observe_only').checked]"))
                self.assertEqual(seen, ["car-save", stored != "{}"])


# --------------------------------------------------------------------------------------------- what is no list, no state
@unittest.skipUnless(NODE, "needs Node to run the panel's own code")
class UnreadTests(unittest.TestCase):
    def test_a_list_that_could_not_be_read_is_said_in_the_pages_language(self):
        data = snapshot()
        data["status"].update(upgrade_pending=True, pending=2)
        data.update(pending=[], pending_error="Upgrade pending: ...", pending_error_code="upgrade_pending")
        for locale, catalog in (("en", ENGLISH), ("ko", KOREAN)):
            with self.subTest(locale):
                data["settings"]["interface_language"] = locale
                seen = run_page(say("{card: ROOT_NODE.all(function (n) { return n.className === 'card pending'; })"
                                    ".map(function (n) { return n.textContent; }), state: HERO.state,"
                                    " facts: HERO.facts.textContent}"), data=data, locale=locale)
                self.assertEqual(seen["card"], [catalog["panel.pending_title"] + catalog["error.upgrade_pending"]])
                self.assertEqual(seen["state"], "attention")
                self.assertIn(catalog["diag.upgrade_pending"], seen["facts"])

    def test_nothing_waiting_is_no_card_as_before(self):
        data = snapshot()
        data["pending"] = []
        self.assertEqual(run_page(say("ROOT_NODE.all(function (n) { return n.className === 'card pending'; }).length"),
                                  data=data), 0)

    def test_a_refused_result_is_said_and_no_state_and_the_state_that_follows_is_drawn(self):
        late = " window.LATE = %s;" % json.dumps(snapshot())
        for given, said in (("{error_code: 'store_unavailable'}", ENGLISH["error.store_unavailable"]),
                            ("{error_code: 'request_failed'}", ""), ("{error_code: 'nobody_knows'}", ""),
                            ("{status: {}}", ""), ("{ok: true}", "")):
            with self.subTest(given=given):
                seen = sidepanel.page(sidepanel.SAVEBAR + """var said = ROOT_NODE.textContent, buttons = ROOT_NODE.all(
                      function (n) { return n.tagName === 'button'; }).length;
                    fire('window', 'openai:set_globals', {globals: {toolOutput: window.LATE}}); await settle();"""
                                      + say("{said: said, buttons: buttons, drawn: !!savebar()}"),
                                      extra="window.__CODEX_AUTO_RESUME__ = %s;" % given + late)
                self.assertEqual(seen, {"said": ENGLISH["panel.unavailable"] + said, "buttons": 0, "drawn": True})

    def test_a_refusal_handed_later_is_said_too(self):
        seen = sidepanel.page("""fire('window', 'openai:set_globals', {globals: {toolOutput: {error_code: 'store_unavailable'}}});"""
                              + say("ROOT_NODE.textContent"), extra="window.__CODEX_AUTO_RESUME__ = undefined;")
        self.assertEqual(seen, ENGLISH["panel.unavailable"] + ENGLISH["error.store_unavailable"])


@unittest.skipUnless(NODE, "needs Node to run the panel's own code")
class ReadAgainAnywayTests(unittest.TestCase):
    def test_a_clock_put_back_does_not_stop_the_page_from_reading_again(self):
        seen = sidepanel.beside_page("await back(16); await back(-3600); var put = READS.length; await back(1);"
                                     " var soon = READS.length; await back(16);" + say("[put, soon, READS.length]"))
        self.assertEqual(seen, [2, 2, 3])

    def test_a_read_nobody_answers_is_given_up_and_its_late_answer_not_taken(self):
        seen = sidepanel.beside_page("""HOLD = true; await back(16); await back(30); var early = READS.length; HOLD = false;
            await back(31); var again = [READS.length, rows()]; ANSWER = function () {
              return Promise.resolve({structuredContent: JSON.parse(JSON.stringify(window.__SERVED__)), content: []}); };
            HELD.forEach(function (go) { go(); }); await settle();"""
                                     + say("{early: early, again: again, late: rows(), reading: READING}"))
        self.assertEqual(seen, {"early": 1, "again": [2, 1], "late": 1, "reading": False})

    def test_a_call_of_the_pages_own_nobody_answers_is_given_up_too(self):
        seen = sidepanel.beside_page("""callTool('list_pending', {}); await back(16); var out = READS.length;
            await back(61);""" + say("[out, READS.length, rows()]"))
        self.assertEqual(seen, [0, 1, 1])

    def test_a_preview_nobody_answers_is_asked_for_again(self):
        seen = sidepanel.beside_page("""var asked = 0, whole = HOST.callTool;
            HOST.callTool = function (name, args) {
              if (name !== 'preview_recovery_message') return whole(name, args);
              asked += 1; return new Promise(function () {}); };
            PREVIEW.last = null; PREVIEW.asking = ''; render(); await settle(); render(); await settle(); var out = asked;
            await back(61);""" + say("[out, asked, rows()]"))
        self.assertEqual(seen, [1, 2, 1])


if __name__ == "__main__":
    unittest.main()
