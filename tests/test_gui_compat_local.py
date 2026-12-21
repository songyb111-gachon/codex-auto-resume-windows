r"""The compatibility card's two lines of v0.6.27-beta.3: "Worked here" (NU13) and "Send route" (NU11).

**Worked here** is the one line directly under "Reported by others", in its form: what this computer's own recoveries on the
exact Codex version came to - `recovered 7 · failed 1 · neither 2`, "none yet", or "-" for a view that cannot be used (and
for a state that could not be read). Its legend follows Reported's, only while the line shows counts. It is read from the
view's `local` (car-control's `worked.rs`), is drawn muted like Reported and never in a state's colour, and decides nothing:
no gate, no state, no word of the ladder, no notice card, nothing on the tray popup.

**Send route** names the way continuations reach Codex: `codex queue`, or Codex's app server where `codex queue` no longer
offers the flags and the app server offers the add - the view's `checks` say it (`queue_flags` FAIL beside
`protocol_queue_add_method` PASS; the second key is in a report only beside the first). "-" for a view that cannot be
used. Its legend says what the app server route means, and only on that route.

The card is exercised on the real compiled window, built and never shown, through reflection, with views the real bridge
produced for the registry's hermetic fixture (tests/test_gui_compat.py's own views), each given a `local` or the checks the
case needs. One module of the GUI set, run through gui_lock.sh.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))
sys.path.insert(0, str(ROOT / "tests"))

import guiscan                                                   # noqa: E402
import test_gui_compat as base                                   # noqa: E402
from codex_auto_resume import compat, l10n                       # noqa: E402

CSC = base.CSC
POWERSHELL = base.POWERSHELL
ENGLISH = l10n.catalog("en")
REAL_RUN = subprocess.run
# The embedding marks a right-to-left window puts round a number (Mirror.Embed): LRE, RLE, PDF.
MARKS = dict.fromkeys(map(ord, "‪‫‬"))


def plain(text: str) -> str:
    return text.translate(MARKS)


PROBE = r"""
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
[Windows.Forms.Application]::SetUnhandledExceptionMode('ThrowException')
[Windows.Forms.Application]::EnableVisualStyles()
[Windows.Forms.Application]::SetCompatibleTextRenderingDefault($false)
$assembly = [Reflection.Assembly]::LoadFile($env:CAR_EXE)
$static = [Reflection.BindingFlags]'Static,NonPublic,Public'
$instance = [Reflection.BindingFlags]'Instance,NonPublic,Public'
$form = $assembly.GetType('CodexAutoResume.SettingsForm', $true)
$parse = $assembly.GetType('CodexAutoResume.Json', $true).GetMethod('Parse', $static)
$utf8 = New-Object Text.UTF8Encoding $false
$work = [string]$env:CAR_WORK
function Read-Json([string]$name) { return $parse.Invoke($null, [object[]]@([IO.File]::ReadAllText((Join-Path $work $name), $utf8))) }
$cases = Read-Json 'cases.json'
$ownState = [Windows.Forms.Control].GetMethod('GetState', $instance)
function Test-Own($control) { return [bool]$ownState.Invoke($control, [object[]]@(2)) }
function Get-Field($target, [string]$name) { return $form.GetField($name, $instance).GetValue($target) }
function Set-Field($target, [string]$name, $value) { $form.GetField($name, $instance).SetValue($target, $value) }
function Invoke-Window($target, [string]$name, [object[]]$arguments) {
    $m = @($form.GetMethods($instance) | Where-Object { $_.Name -eq $name -and $_.GetParameters().Count -eq $arguments.Count })[0]
    return $m.Invoke($target, $arguments)
}
$nowhere = [string](Join-Path $work 'nowhere')
$bridgeType = $assembly.GetType('CodexAutoResume.Bridge', $true)
$persistentType = $assembly.GetType('CodexAutoResume.PersistentBridge', $true)
$three = @($form.GetConstructors($instance) | Where-Object { $_.GetParameters().Count -eq 3 })[0]
function New-Window($strings) {
    $once = $bridgeType.GetConstructors($instance)[0].Invoke([object[]]@($nowhere))
    $bridge = $persistentType.GetConstructors($instance)[0].Invoke([object[]]@($nowhere, $once))
    $window = $three.Invoke([object[]]@($bridge, $strings, [Drawing.SystemFonts]::MessageBoxFont))
    Set-Field $window 'auditing' $true
    $window.TopLevel = $false
    return $window
}
$palette = $assembly.GetType('CodexAutoResume.Palette', $true)
$out = @{ palette = @{}; cards = @{}; order = @() }
foreach ($name in @('Secondary', 'Ink', 'Success', 'Danger', 'Attention', 'Warning', 'Accent')) {
    $out.palette[$name] = [int]$palette.GetField($name, $static).GetValue($null).ToArgb()
}
function Look($window) {
    $legend = Get-Field $window 'compatLegend'
    $local = Get-Field $window 'compatLocal'
    $route = Get-Field $window 'compatRoute'
    return @{ overall = [string](Get-Field $window 'compatOverall').Text; reported = [string](Get-Field $window 'compatReported').Text
              local = [string]$local.Text; route = [string]$route.Text; server = [string](Get-Field $window 'compatServer').Text
              legend = [string]$legend.Text; legendShown = (Test-Own $legend)
              localInk = [int]$local.ForeColor.ToArgb(); routeInk = [int]$route.ForeColor.ToArgb()
              localType = [string]$local.GetType().Name; routeType = [string]$route.GetType().Name
              notice = [string](@((Get-Field $window 'compatNotice').Controls | ForEach-Object { [string]$_.AccessibleName }) -join "`n") }
}
$windows = @{}
foreach ($case in $cases['cases']) {
    $locale = [string]$case['locale']
    if (-not $windows.ContainsKey($locale)) {
        $w = New-Window (Read-Json ('strings-' + $locale + '.json'))
        Invoke-Window $w 'ShowPage' @('diagnostics') | Out-Null
        $windows[$locale] = $w
    }
    $w = $windows[$locale]
    Invoke-Window $w 'ApplyCompatibility' @((Read-Json ([string]$case['view'] + '.json')), $false) | Out-Null
    $out.cards[[string]$case['name']] = Look $w
}
# The facts in the order the card draws them: each name and its value.
$w = $windows['en']
$grid = (Get-Field $w 'compatOverall').Parent
$out.order = @($grid.Controls | ForEach-Object { [string]$_.Text })
foreach ($w in $windows.Values) { $w.Dispose() }
[IO.File]::WriteAllText((Join-Path $work 'result.json'), ($out | ConvertTo-Json -Depth 6 -Compress), $utf8)
"""

COUNTED = {"state": "counted", "recovered": 7, "failed": 1, "neither": 2, "last_day": "2026-12-01"}
APP_SERVER = {"queue_flags": "FAIL", "protocol_queue_add_method": "PASS"}


def with_local(view: dict, local) -> dict:
    made = json.loads(json.dumps(view))
    if local is None:
        made.pop("local", None)
    else:
        made["local"] = local
    return made


def with_checks(view: dict, **checks) -> dict:
    made = json.loads(json.dumps(view))
    made["checks"].update(checks)
    return made


@unittest.skipUnless(CSC.is_file() and POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class CardTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.folder = tempfile.TemporaryDirectory()
        work = Path(cls.folder.name)
        exe = work / "CodexAutoResumeSettings.exe"
        subprocess.run([str(CSC), "/nologo", "/target:winexe", "/platform:x64", "/out:" + str(exe),
                        "/reference:System.dll", "/reference:System.Drawing.dll", "/reference:System.Windows.Forms.dll",
                        *[str(path) for path in guiscan.sources()]],
                       check=True, capture_output=True, timeout=300)
        views = base.CardTests.views()
        ok = views["ok"]
        now = time.time()
        gone = compat.unusable_view("engine_changed", data=ok["data"], checked_at=now - 30, engine=ok["engine"])
        reported = dict(json.loads(json.dumps(ok)), reported={"state": "reported", "reports": 5, "worked": 3, "failed": 1,
                                                              "neither": 1, "both": 0})
        made = {
            "ok": ok,                                                   # no `local` at all: a view from before NU13
            "counted": with_local(ok, COUNTED),
            "counted_big": with_local(ok, dict(COUNTED, recovered=1234567, failed=0, neither=0)),
            "counted_reported": with_local(reported, COUNTED),
            "none_yet": with_local(ok, {"state": "none_yet", "recovered": 0, "failed": 0, "neither": 0, "last_day": None}),
            "unavailable": with_local(ok, {"state": "unavailable", "recovered": 0, "failed": 0, "neither": 0,
                                           "last_day": None}),
            "a_word_it_does_not_have": with_local(ok, dict(COUNTED, state="VERIFIED")),
            "unusable_counted": with_local(gone, COUNTED),
            "on_queue": with_checks(ok, queue_flags="PASS"),
            "on_app_server": with_checks(ok, **APP_SERVER),
            "app_server_counted": with_local(with_checks(ok, **APP_SERVER), COUNTED),
            "queue_gone_no_add": with_checks(ok, queue_flags="FAIL"),
            "queue_gone_add_fails": with_checks(ok, queue_flags="FAIL", protocol_queue_add_method="FAIL"),
            "add_beside_a_working_queue": with_checks(ok, queue_flags="PASS", protocol_queue_add_method="PASS"),
            "unusable_app_server": with_checks(gone, **APP_SERVER),
        }
        cls.views_ = made
        for name, view in made.items():
            (work / (name + ".json")).write_text(json.dumps(view), encoding="utf-8")
        for locale in l10n.LOCALES:
            (work / ("strings-%s.json" % locale)).write_text(json.dumps(
                {"ok": True, "language": locale, "strings": l10n.catalog(locale), "preference": locale,
                 "system_language": locale, "endonyms": dict(l10n.ENDONYMS)}, ensure_ascii=False), encoding="utf-8")
        listed = [{"name": name, "view": name, "locale": "en"} for name in made]
        listed += [{"name": "%s:%s" % (locale, name), "view": name, "locale": locale}
                   for locale in l10n.LOCALES if locale != "en"
                   for name in ("counted", "none_yet", "app_server_counted")]
        (work / "cases.json").write_text(json.dumps({"cases": listed}), encoding="utf-8")
        probe = work / "probe.ps1"
        probe.write_text(PROBE, encoding="utf-8")
        cls.result = REAL_RUN([str(POWERSHELL), "-STA", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                               "-File", str(probe)], capture_output=True, text=True, encoding="utf-8", errors="replace",
                              timeout=900, env=dict(os.environ, CAR_EXE=str(exe), CAR_WORK=str(work)))
        answer = work / "result.json"
        cls.answer = json.loads(answer.read_text(encoding="utf-8-sig")) if answer.is_file() else {}

    @classmethod
    def tearDownClass(cls):
        cls.folder.cleanup()

    def setUp(self):
        if not self.answer:
            self.fail("the probe did not run: " + (self.result.stderr or self.result.stdout)[-3000:])

    def card(self, name):
        return self.answer["cards"][name]

    def ladder(self, locale="en", name="ok"):
        """The meanings of the words the card shows, in the registry's order (tests/test_gui_compat.py): the overall
        word and every part's state - COMPATIBLE and the fixture's UNKNOWN part."""
        view = self.views_[name]
        states = {entry["state"] for entry in view["capabilities"].values() if entry["reason"] != "not_implemented"}
        states.add({"structurally_compatible": "COMPATIBLE"}[view["overall"]])
        table = l10n.catalog(locale)
        return [table["compat.meaning." + state] for state in compat.STATES if state in states]

    def counts(self, locale="en", **fields):
        said = l10n.catalog(locale)["compat.local.counts"]
        for key, value in dict(COUNTED, **fields).items():
            said = said.replace("{%s}" % key, str(value))
        return said

    # ---------------------------------------------------------------- Worked here
    def test_the_counts_are_said_in_the_words_of_the_catalog_with_digits(self):
        self.assertEqual(self.card("counted")["local"], "recovered 7 · failed 1 · neither 2")
        self.assertEqual(self.card("counted")["local"], self.counts())
        self.assertEqual(self.card("counted_big")["local"], "recovered 1234567 · failed 0 · neither 0")

    def test_none_yet_is_said_as_none_yet(self):
        self.assertEqual(self.card("none_yet")["local"], ENGLISH["compat.local.none_yet"])
        self.assertEqual(ENGLISH["compat.local.none_yet"], "none yet")

    def test_a_view_that_cannot_be_used_or_a_state_that_cannot_be_read_is_a_dash(self):
        for name in ("ok", "unavailable", "a_word_it_does_not_have", "unusable_counted"):
            with self.subTest(name):
                self.assertEqual(self.card(name)["local"], "-")

    def test_the_line_is_directly_under_reported_and_in_its_form(self):
        order = self.answer["order"]
        names = [ENGLISH["compat.reported"], ENGLISH["compat.local"]]
        at = order.index(names[0])
        self.assertEqual(order[at + 2], names[1], "the Worked here name sits right after Reported's value")
        self.assertEqual(order[at + 4], ENGLISH["compat.server"], "and the server line follows it")
        for name in ("counted", "none_yet", "ok"):
            with self.subTest(name):
                card = self.card(name)
                self.assertEqual((card["localType"], card["routeType"]), ("WrapLabel", "WrapLabel"))

    def test_it_is_muted_as_reported_is_and_never_in_a_states_colour(self):
        palette = self.answer["palette"]
        for name in ("counted", "none_yet", "unavailable", "ok"):
            with self.subTest(name):
                ink = self.card(name)["localInk"]
                self.assertEqual(ink, palette["Secondary"])
                for state in ("Success", "Danger", "Attention", "Warning", "Accent"):
                    self.assertNotEqual(ink, palette[state], state)

    def test_its_legend_follows_reported_s_and_only_while_it_shows_counts(self):
        ladder = self.ladder()
        self.assertGreater(len(ladder), 1)
        self.assertEqual(self.card("ok")["legend"].splitlines(), ladder, "no `local`: the legend is the ladder's alone")
        self.assertEqual(self.card("counted")["legend"].splitlines(), ladder + [ENGLISH["compat.local.meaning"]])
        self.assertEqual(self.card("counted_reported")["legend"].splitlines(),
                         ladder + [ENGLISH["compat.reported.meaning"], ENGLISH["compat.local.meaning"]],
                         "after Reported's meaning, not before")
        for name in ("none_yet", "unavailable", "a_word_it_does_not_have"):
            with self.subTest(name):
                self.assertEqual(self.card(name)["legend"].splitlines(), ladder)
        self.assertEqual(self.card("unusable_counted")["legend"], "", "a view that cannot be used explains nothing")
        self.assertFalse(self.card("unusable_counted")["legendShown"])

    def test_the_legend_says_what_the_line_is_not(self):
        said = ENGLISH["compat.local.meaning"]
        for part in ("this computer's own records", "never sent anywhere", "change nothing", "not a check",
                     "does not make a version verified"):
            with self.subTest(part):
                self.assertIn(part, said)
        self.assertTrue(ENGLISH["compat.meaning.COMPATIBLE"].endswith(
            "Worked here shows what this computer's own recoveries on it came to."))

    def test_it_changes_nothing_the_card_says_about_the_ladder(self):
        """The same view with and without `local` says the same overall word, notices and Reported line."""
        without, counted = self.card("ok"), self.card("counted")
        for key in ("overall", "reported", "server", "notice"):
            self.assertEqual(without[key], counted[key], key)
        for name in ("none_yet", "unavailable", "a_word_it_does_not_have"):
            self.assertEqual(self.card(name)["overall"], without["overall"], name)

    # ---------------------------------------------------------------- Send route
    def test_the_route_is_codex_queue_unless_the_checks_name_the_app_server(self):
        queue = ENGLISH["compat.route.queue"]
        self.assertEqual(queue, "codex queue")
        for name in ("ok", "on_queue", "queue_gone_no_add", "queue_gone_add_fails", "add_beside_a_working_queue", "counted"):
            with self.subTest(name):
                self.assertEqual(self.card(name)["route"], queue)
        for name in ("on_app_server", "app_server_counted"):
            with self.subTest(name):
                self.assertEqual(self.card(name)["route"], ENGLISH["compat.route.app_server"])
        self.assertEqual(ENGLISH["compat.route.app_server"], "Codex's app server (codex queue changed)")

    def test_a_view_that_cannot_be_used_has_no_route(self):
        self.assertEqual(self.card("unusable_app_server")["route"], "-")
        self.assertEqual(self.card("unusable_app_server")["legend"], "")

    def test_the_route_legend_is_said_only_on_the_app_server(self):
        ladder = self.ladder()
        self.assertEqual(self.card("on_app_server")["legend"].splitlines(), ladder + [ENGLISH["compat.route.meaning"]])
        self.assertEqual(self.card("app_server_counted")["legend"].splitlines(),
                         ladder + [ENGLISH["compat.local.meaning"], ENGLISH["compat.route.meaning"]])
        for name in ("ok", "on_queue", "queue_gone_no_add", "queue_gone_add_fails", "add_beside_a_working_queue"):
            with self.subTest(name):
                self.assertNotIn(ENGLISH["compat.route.meaning"], self.card(name)["legend"])

    def test_the_route_changes_nothing_the_card_says_about_the_ladder(self):
        for key in ("overall", "reported", "notice"):
            self.assertEqual(self.card("on_app_server")[key], self.card("ok")[key], key)

    # ---------------------------------------------------------------- every language
    def test_every_language_says_both_lines_in_its_own_words(self):
        for locale in l10n.LOCALES:
            if locale == "en":
                continue
            table = l10n.catalog(locale)
            with self.subTest(locale=locale):
                counted = self.card("%s:counted" % locale)
                self.assertEqual(plain(counted["local"]), self.counts(locale))
                self.assertEqual(self.card("%s:none_yet" % locale)["local"], table["compat.local.none_yet"])
                served = self.card("%s:app_server_counted" % locale)
                self.assertEqual(served["route"], table["compat.route.app_server"])
                self.assertEqual(served["legend"].splitlines(),
                                 self.ladder(locale) + [table["compat.local.meaning"], table["compat.route.meaning"]])
                self.assertNotEqual(counted["local"], self.card("counted")["local"], "English left in %s" % locale)
                english = l10n.catalog("en")
                for key in ("compat.local", "compat.local.counts", "compat.local.none_yet", "compat.local.meaning",
                            "compat.route", "compat.route.app_server", "compat.route.meaning"):
                    self.assertNotEqual(table[key], english[key], "English left in %s: %s" % (locale, key))

    # ---------------------------------------------------------------- by construction
    def test_the_window_reads_the_two_lines_from_the_view_and_nothing_else_names_their_words(self):
        compat_cs = (ROOT / "src" / "gui" / "DashboardCompat.cs").read_text(encoding="utf-8")
        section = compat_cs[compat_cs.index("private TableLayoutPanel BuildCompatibility()"):]
        self.assertLess(section.index("compatReported = Fact("), section.index("compatLocal = Fact("))
        self.assertLess(section.index("compatLocal = Fact("), section.index("compatServer = Fact("))
        self.assertLess(section.index("compatServer = Fact("), section.index("compatRoute = Fact("))
        self.assertLess(section.index("compatRoute = Fact("), section.index("compatChecked = Fact("))
        self.assertIn("compatLocal.ForeColor = Secondary;", section)
        self.assertNotIn("compatRoute.ForeColor", section, "an ordinary fact, as the server's line is")
        local_line = base.method(compat_cs, "internal string LocalLine(")
        reads = set(re.findall(r'(?:Str|Number)\(local, "([a-z_]+)"\)', local_line))
        self.assertEqual(reads, {"state", "recovered", "failed", "neither"}, "never the day, never a conversation")
        self.assertNotIn("CompatState(", local_line + base.method(compat_cs, "internal string RouteLine("),
                         "neither is a step of the ladder")
        route = base.method(compat_cs, "internal static bool OnAppServer(")
        self.assertIn('Str(checks, "protocol_queue_add_method") == "PASS"', route)
        self.assertIn('Str(checks, "queue_flags") == "FAIL"', route)
        for name in sorted((ROOT / "src" / "gui").glob("*.cs")) + sorted((ROOT / "src" / "advanced" / "gui").glob("*.cs")):
            text = name.read_text(encoding="utf-8")
            for key in ("compat.local", "compat.route", "compatLocal", "compatRoute"):
                if name.name == "DashboardCompat.cs":
                    continue
                with self.subTest(file=name.name, key=key):
                    self.assertNotIn(key, text, "nothing but the compatibility card says it")

    def test_neither_line_is_an_input_of_the_overall_word_or_a_notice(self):
        compat_cs = (ROOT / "src" / "gui" / "DashboardCompat.cs").read_text(encoding="utf-8")
        write = base.method(compat_cs, "private void WriteCompatibility()")
        overall = write[write.index("string overall = "):write.index("var engine = Map(view")]
        self.assertNotIn("local", overall)
        self.assertNotIn("compatRoute", overall)
        notices = [line for line in write.splitlines() if "notices.Add(" in line]
        self.assertTrue(notices)
        for line in notices:
            self.assertNotIn("local", line)
            self.assertNotIn("route", line.lower())


if __name__ == "__main__":
    unittest.main()
