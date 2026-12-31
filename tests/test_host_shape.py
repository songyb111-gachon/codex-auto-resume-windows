"""Native tray boundaries, menu words and contracts shared with the core and panel."""
from __future__ import annotations

from pathlib import Path
import re
import sys
import unittest

import current_words

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests"))


TRAY = ROOT / "src/rust/crates/car-tray"
SRC = TRAY / "src"


def source(name: str) -> str:
    return (ROOT / name).read_text(encoding="utf-8")


def surfaces():
    return tuple(sorted(SRC.rglob("*.rs")))


def written(name):
    text = re.sub(r"//[^\n]*|/\*.*?\*/", "", source(name), flags=re.S)
    return re.sub(r'"(?:[^"\\\n]|\\.)*"', '""', text)


class HostListTests(unittest.TestCase):
    def test_every_surface_source_is_listed_once_and_is_there(self):
        modules = re.findall(r"(?m)^(?:pub )?mod (\w+);", source(SRC / "lib.rs"))
        files = [p.stem for p in SRC.glob("*.rs") if p.stem not in {"lib", "main"}]
        self.assertCountEqual(modules, files + [p.parent.name for p in SRC.glob("*/mod.rs")])

    def test_no_surface_source_is_part_of_the_window(self):
        self.assertNotIn("car-window", source(TRAY / "Cargo.toml"))

    def test_every_source_under_gui_is_in_a_list(self):
        for path in surfaces():
            if path.parent == SRC:
                continue
            parent = path.parent.with_suffix(".rs")
            if not parent.exists():
                parent = path.parent / "mod.rs"
            name = path.parent.name if path.name == "mod.rs" else path.stem
            if path.name == "mod.rs":
                parent = path.parent.parent / "lib.rs"
            self.assertIn("mod " + name + ";", source(parent), str(path))


class AskWindowsNothingTests(unittest.TestCase):
    def test_the_layout_half_declares_no_windows_library_and_names_no_window_class(self):
        for name in ("words", "plan", "popup/layout", "menu", "tip"):
            self.assertNotRegex(written(SRC / (name + ".rs")), r"\b(?:windows(?:_sys)?::|unsafe|HWND|extern)\b")

    def test_the_tips_plan_reads_only_the_brand(self):
        tip = written(SRC / "tip.rs")
        self.assertIn("use car_brand::", tip)
        self.assertNotRegex(tip, r"\b(?:car_platform|car_ui|std::(?:fs|net|process))\b")


class OneDefinitionTests(unittest.TestCase):
    def test_no_two_sources_declare_the_same_type(self):
        # The crate root owns the public modules. Rust rejects duplicate types in each module.
        exports = re.findall(r"(?m)^pub mod (\w+);", written(SRC / "lib.rs"))
        self.assertEqual(len(exports), len(set(exports)))


class TipCardTests(unittest.TestCase):
    def test_the_card_is_made_by_the_icon_on_a_hover_and_by_nothing_else(self):
        host = source(SRC / "surfaces.rs")
        self.assertEqual(host.count("Tip::show("), 1)
        self.assertIn("Tip::show(icon, point, &self.clock)", host.split("Input::Tip(point) => {")[1].split("Input::Hide")[0])

    def test_the_cards_window_never_takes_the_focus_or_a_click(self):
        layer = rust("crates/car-platform/src/ui/tray/layer.rs")
        self.assertRegex(layer, r"if !matches!\(kind, Kind::Menu \| Kind::Popup\) \{\s*style \|= WS_EX_NOACTIVATE")
        self.assertRegex(layer, r"if kind == Kind::Tip \{\s*style \|= WS_EX_TRANSPARENT")
        self.assertIn("WM_NCHITTEST if s.kind == Kind::Tip", layer)

    def test_what_the_icon_asks_of_the_card(self):
        tip = source(SRC / "tip_card.rs").split("impl Tip {")[1].split("#[test]")[0]
        self.assertEqual(re.findall(r"pub fn (\w+)", tip), ["show", "follow_settings", "done", "hide", "tick"])

    def test_the_cards_numbers_are_the_plans(self):
        tip = source(SRC / "tip.rs")
        self.assertIn("px(360.)", tip)
        self.assertIn("round(8. * plan.scale)", tip)


class MenuFallbackTests(unittest.TestCase):
    def test_every_fallback_of_the_menu_is_the_english_sentence(self):
        english = current_words.read("en")
        text = source(SRC / "menu.rs")
        labels = dict(re.findall(r'word\("(menu\.\w+)", "([^"]+)"\)', text))
        self.assertGreaterEqual(len(labels), 6)
        powers = dict(re.findall(r'"(\w+)" => "([^"]+)"', text.split("let fallback = match armed {")[1].split("};")[0]))
        self.assertEqual(set(powers), {"sleep", "hibernate", "shut_down"})
        labels.update(("menu.power_off." + key, value) for key, value in powers.items())
        for key, value in labels.items():
            self.assertEqual(english[key], value, key)


class ReachTests(unittest.TestCase):
    # Rust channel operations and the Send trait are local to the tray.
    NOT_SENDS = {"Queue", "Send", "Sender", "queue", "send"}

    def test_no_name_in_them_sends_submits_or_queues(self):
        offenders = {}
        for name in surfaces():
            text = re.sub(r"#\[test\]\s+fn \w+", "", written(name))
            for word in set(re.findall(r"\b\w+\b", text)):
                if re.search(r"send|submit|queue|dispatch|backend|engine", word, re.I) and word not in self.NOT_SENDS:
                    offenders.setdefault(word, []).append(name)
        # These two test fixtures queue a mouse click on the cancel button.
        self.assertEqual(offenders, {"queue_cancel": [SRC / "card/ledger/presentation.rs",
                                                       SRC / "cards/tests/delivery.rs"]})

    def test_they_drive_nobody_else_s_window_and_open_no_connection(self):
        forbidden = re.compile(r"\bSendInput\b|\bkeybd_event\b|\bmouse_event\b|\bSetCursorPos\b|\bPrintWindow\b|\bBitBlt\b|"
                               r"\bProcess\.Start\b|\bProcessStartInfo\b|System\.Net|\bSocket\b|\bHttpClient\b|\bWebClient\b|"
                               r"\bAccessibleObjectFromWindow\b|\bUIAutomation\w*\b")
        for name in surfaces():
            with self.subTest(name):
                self.assertEqual(forbidden.findall(written(name)), [])
        # Explorer's overflow flyout is asked of, never driven (tray_place.py's rule): FindWindow is the icon's placement alone.
        for name in surfaces():
            if name.name != "placement.rs":
                with self.subTest(name):
                    self.assertEqual(re.findall(r"\bFindWindow\w*\b", written(name)), [])

    def test_they_use_nothing_that_can_submit(self):
        manifest = source(TRAY / "Cargo.toml").split("[dependencies]")[1].split("[dev-dependencies]")[0]
        self.assertEqual(set(re.findall(r"(?m)^([\w-]+)\s*=", manifest)),
                         {"car-brand", "car-machine", "car-platform", "car-surface", "car-ui", "car-words"})
        for name in surfaces():
            self.assertNotRegex(written(name), r"\b(?:car_engine|car_watcher|std::net|TcpStream|UdpSocket|Command::new)\b")


def rust(name: str) -> str:
    """A Rust source of the port, without its comments."""
    text = (ROOT / "src" / "rust" / name).read_text(encoding="utf-8")
    return re.sub(r"//[^\n]*", "", text)


def rust_words(text: str, constant: str) -> tuple[str, ...]:
    """The words of `pub const <constant>: [&str; N] = [...]`, in order."""
    found = re.search(r"pub const %s: \[&str; (\d+)\] = \[(.*?)\];" % constant, text, re.S)
    if found is None:
        raise AssertionError("no %s in the source" % constant)
    words = tuple(re.findall(r'"([^"\\]*)"', found.group(2)))
    if len(words) != int(found.group(1)):
        raise AssertionError("%s says %s words and has %d" % (constant, found.group(1), len(words)))
    return words


class EditionTwinTests(unittest.TestCase):
    """The panel, native Dashboard and every tray tooltip agree on the unnamed edition."""

    @staticmethod
    def unnamed() -> str:
        words = rust("crates/car-tray/src/words.rs")
        found = re.search(r'if !edition\.is_empty\(\) && edition != "([^"]+)"', words)
        if found is None:
            raise AssertionError("the tray has no unnamed edition")
        return found.group(1)

    def test_the_hosts_unnamed_edition_is_the_standard_edition_the_core_shows(self):
        from codex_auto_resume import edition
        from codex_auto_resume.domain.plug import NULL, Edition
        self.assertEqual(self.unnamed(), str(Edition.STANDARD))
        self.assertEqual(edition.shown(NULL), self.unnamed())

    def test_the_panels_heading_names_no_edition_where_the_hosts_icon_names_none(self):
        script = source("src/codex_auto_resume/mcp/assets/panel.js")
        heading = script[script.index("function renderHero("):]
        heading = heading[:heading.index("var line = ")]
        self.assertIn("var named = status.edition && status.edition !== '%s';" % self.unnamed(), heading)
        self.assertIn("if (named) eyebrow.appendChild(element('span', 'edition', "
                      "t('edition.' + status.edition, status.edition)));", heading)

    def test_the_dashboards_version_line_names_no_edition_where_the_hosts_icon_names_none(self):
        hero = rust("crates/car-window/src/hero.rs")
        self.assertIn('.filter(|s| !s.is_empty() && *s != "%s")' % self.unnamed(), hero)
        self.assertIn('.map(|s| text(&format!("edition.{s}")))', hero)

    def test_the_watcher_hands_the_hosts_icon_the_edition_that_runs(self):
        """Twin of TooltipTests.test_the_watcher_hands_its_icon_the_edition_that_runs: the core's surfaces event carries
        `edition.shown(plug)`, the host's pump hands it to the icon, and every tooltip the icon makes is given it."""
        app = rust("crates/car-watcher/src/app.rs")
        self.assertIn("let edition = car_policy::plug::edition::shown(&self.plug);", app)
        events = rust("crates/car-watcher/src/events.rs")
        self.assertIn('("edition", Value::from(edition)),', events)
        surfaces = rust("crates/car-tray/src/surfaces.rs")
        self.assertIn("Icon::create(event, self.actions.clone())", surfaces)
        icon = rust("crates/car-tray/src/icon.rs")
        self.assertIn("content: Content::new(e)", icon)
        self.assertIn('edition: text(event, "edition").into()', icon)
        self.assertEqual(icon.count("words::parts("), 1)
        self.assertRegex(icon, r"words::parts\([^)]*self.shown\(\),\s*&self.content.catalog,\s*now\(\),\s*&self.content.edition,")
        self.assertGreaterEqual(icon.count(".tooltip()"), 3)
        self.assertEqual(icon.count(".tooltip()"), icon.count("self.parts().tooltip()"))


class VocabularyTwinTests(unittest.TestCase):
    """Twin of tests/test_vocabulary.py's three UI lists (ListTests' frozen members, HomeTests' homes and the attention
    overlays beside `Overlay`): the port's own lists - car-surface's popup model (STATES, ATTENTION_OVERLAYS) and the
    host's icon (car-brand ICON_STATES) - have the members the Python UI's had, by the same digest."""

    def test_the_ports_lists_are_the_vocabularys(self):
        import test_vocabulary as vocabulary
        v = vocabulary.v
        model = rust("crates/car-surface/src/popup/model.rs")
        icon = re.search(r"pub static ICON_STATES: D = D::L\(&\[(.*?)\]\);",
                         rust("crates/car-brand/src/tables_gen.rs"), re.S)
        self.assertIsNotNone(icon)
        port = {"ui.tray.ICON_STATES": tuple(re.findall(r'"([^"\\]*)"', icon.group(1))),
                "ui.popup.STATES": rust_words(model, "STATES"),
                "ui.popup.ATTENTION_OVERLAYS": frozenset(rust_words(model, "ATTENTION_OVERLAYS"))}
        for name, value in port.items():
            with self.subTest(name):
                kind, members = vocabulary.shape(value)
                self.assertEqual((kind, len(value), vocabulary.digest(members)), vocabulary.LISTS[name],
                                 "its members are now %s" % sorted(members))
        self.assertEqual(port["ui.popup.STATES"], tuple(v.ActivityState))
        self.assertEqual(port["ui.tray.ICON_STATES"], tuple(v.IconState))
        self.assertLessEqual(port["ui.popup.ATTENTION_OVERLAYS"], set(v.Overlay))


class HandoverTwinTests(unittest.TestCase):
    """Twin of tests/test_tray_reuses_window.py WindowSideTests' "the mark and the answer are the same on both sides": the
    Dashboard's WM_COPYDATA mark and answer are the ones the port's hand-over (car-platform/src/handover.rs) sends and
    takes, as they were win/handover.py's."""

    def test_the_mark_and_the_answer_are_the_same_on_both_sides(self):
        handover = rust("crates/car-platform/src/handover.rs")
        peer = rust("crates/car-platform/src/ui/peer.rs")
        answer = rust("crates/car-platform/src/ui/window/answer.rs")

        def port(name):
            found = re.search(r"pub const %s: usize = (0x[0-9A-Fa-f_]+);" % name, handover)
            self.assertIsNotNone(found, name)
            return int(found.group(1).replace("_", ""), 16)

        self.assertEqual(port("OPEN_REQUEST_MARK"), 0x43415250)
        self.assertEqual(port("OPEN_REQUEST_TAKEN"), 0x4F50454E)
        self.assertIn("copy.dwData != OPEN_REQUEST_MARK", peer)
        self.assertIn("WM_COPYDATA =>", answer)
        self.assertIn("peer::received(l)", answer)
        self.assertIn("LRESULT(crate::handover::OPEN_REQUEST_TAKEN as isize)", answer)
        self.assertRegex(handover, r"\bWM_COPYDATA\b,")
        self.assertIn("dwData: OPEN_REQUEST_MARK,", handover)
        self.assertIn("answer == OPEN_REQUEST_TAKEN", handover)


if __name__ == "__main__":
    unittest.main()
