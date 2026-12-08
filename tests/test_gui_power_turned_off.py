r"""v0.6.27 betas, the maintainer's audit answer O4: while CAR_NO_POWER_ACTION is set for the program, the core's `power-action`
offers no action, each with the reason `no_power_action` - and the Dashboard's power card says so in one line, as it says
an account without the privilege once for all three (gui/SettingsPower.cs, ShowPower).

The source half reads the window with guiscan; the words half holds the key in every catalog the product ships - the
Python's catalogs and the Rust core's beta words (rust/crates/car-words/src/beta.rs `TRANSLATED`), the same sentence in
each language, never English left in another; the built half compiles the real window, never shown and asking no bridge
(it is audited), and drives the card through the answer the Rust core gives with the variable set, in English and in
Korean. A module of its own: test_gui_power_action is v0.6.26's, kept as the tag has it.
"""
from __future__ import annotations

import json
from pathlib import Path
import re
import tempfile
import unittest

import guiscan
from codex_auto_resume import l10n, settings
from test_gui_v0611_access import CSC, POWERSHELL, compile_window, reply, run_probe

ROOT = Path(__file__).resolve().parents[1]
KEY = "power.unavailable.no_power_action"
REASON = "no_power_action"
ENGLISH = ("Nothing is offered: CAR_NO_POWER_ACTION is set for this program, so it never puts this PC to sleep or shuts it "
           "down.")
BETA = ROOT / "rust" / "crates" / "car-words" / "src" / "beta.rs"


def show_power() -> str:
    whole = guiscan.whole()
    found = re.search(r"(?m)^[ \t]*private void ShowPower\(", whole)
    if found is None:
        raise guiscan.ScanError("SettingsForm has no ShowPower")
    return guiscan._block(whole, found.start())


def beta_words() -> dict:
    """beta.rs's sentences of KEY, by locale, as the Rust source writes them (a pair on one line, or on three where
    rustfmt breaks a long one)."""
    source = BETA.read_text(encoding="utf-8")
    start = source.index('key: "%s"' % KEY)
    block = source[start:source.index("],", start)]
    pair = r'\(\s*"([A-Za-z-]+)",\s*"((?:[^"\\]|\\.)*)",?\s*\)'
    return {locale: json.loads('"%s"' % text) for locale, text in re.findall(pair, block)}


class SourceTests(unittest.TestCase):
    def test_the_reason_is_said_once_for_all_three_as_no_privilege_is(self):
        shown = show_power()
        self.assertIn('else if (reason == "%s") turnedOff = true;' % REASON, shown)
        self.assertIn("if (privilege || turnedOff) offered.Clear();", shown)
        self.assertRegex(shown, r'turnedOff\s*\?\s*S\("%s",\s*"%s"\)' % (re.escape(KEY), re.escape(ENGLISH)))

    def test_nothing_can_be_turned_on_or_picked_while_it_is_set(self):
        shown = show_power()
        self.assertIn("&& !privilege && !turnedOff;", shown)
        self.assertIn("(!privilege && !turnedOff && powerAction.Items.Count > 0)", shown)


class WordsTests(unittest.TestCase):
    def test_every_catalog_has_the_line_in_its_own_words(self):
        english = l10n._read(l10n.DEFAULT)
        self.assertEqual(english[KEY], ENGLISH)
        keys = list(english)
        self.assertEqual(keys.index(KEY), keys.index("power.unavailable.privilege") + 1, "right after the privilege line")
        for locale in l10n.LOCALES:
            with self.subTest(locale):
                said = l10n._read(locale)[KEY]
                self.assertIn("CAR_NO_POWER_ACTION", said)
                if locale != l10n.DEFAULT:
                    self.assertNotEqual(said, ENGLISH, "English left in another language")
                    self.assertNotEqual(said, l10n._read(locale)["power.unavailable.privilege"])

    def test_the_rust_core_says_the_same_words_in_every_language(self):
        words = beta_words()
        self.assertEqual(list(words), list(l10n.LOCALES), "every shipped language, in the catalogs' order")
        for locale in l10n.LOCALES:
            with self.subTest(locale):
                self.assertEqual(words[locale], l10n._read(locale)[KEY])


PROBE = r"""
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
[Windows.Forms.Application]::SetUnhandledExceptionMode('ThrowException')
$assembly = [Reflection.Assembly]::LoadFile($env:CAR_EXE)
$flags = [Reflection.BindingFlags]'Instance,Static,NonPublic,Public'
$F = $assembly.GetType('CodexAutoResume.SettingsForm', $true)
$PB = $assembly.GetType('CodexAutoResume.PersistentBridge', $true)
$BT = $assembly.GetType('CodexAutoResume.Bridge', $true)
$J = $assembly.GetType('CodexAutoResume.Json', $true)
$CH = $assembly.GetType('CodexAutoResume.Choice', $true)
$utf8 = New-Object Text.UTF8Encoding $false
function Read($name) { return [IO.File]::ReadAllText((Join-Path $env:CAR_WORK $name), $utf8) }
function Parse([string]$text) { return ,$J.GetMethod('Parse', $flags).Invoke($null, [object[]]@($text)) }
function Call($name, $arguments) {
  $given = New-Object 'object[]' $arguments.Count
  for ($i = 0; $i -lt $arguments.Count; $i++) {
    $value = $arguments[$i]
    if ($null -ne $value -and $value -is [psobject]) { $value = $value.PSObject.BaseObject }
    $given[$i] = $value
  }
  return $F.GetMethod($name, $flags).Invoke($script:form, $given)
}
function Field($name) { return $F.GetField($name, $flags).GetValue($script:form) }
[string]$nowhere = Join-Path $env:CAR_WORK 'nowhere'
$make = $F.GetConstructor($flags, $null, [type[]]@($PB, [Collections.Generic.Dictionary[string,object]], [Drawing.Font]), $null)
$out = @{}
foreach ($locale in @('en', 'ko')) {
  # A window whose bridge does not exist, never shown (not a top-level window) and audited, so it asks nothing.
  $bridge = $BT.GetConstructor($flags, $null, [type[]]@([string]), $null).Invoke([object[]]@($nowhere))
  $persistent = $PB.GetConstructor($flags, $null, [type[]]@([string], $BT), $null).Invoke([object[]]@($nowhere, $bridge))
  $script:form = $make.Invoke([object[]]@($persistent.PSObject.BaseObject, (Parse (Read ('strings-' + $locale + '.json'))), [Drawing.SystemFonts]::MessageBoxFont))
  $F.GetField('auditing', $flags).SetValue($script:form, $true)
  $script:form.TopLevel = $false
  $script:form.ClientSize = New-Object Drawing.Size 1000, 664
  Call 'BuildEditors' @((Parse (Read 'schema.json')), (Parse (Read 'settings.json'))) | Out-Null
  $script:form.PerformLayout()
  $out[$locale] = @{}
  foreach ($case in (ConvertFrom-Json (Read 'options.json'))) {
    Call 'ApplyPowerOptions' @((Parse ($case.options | ConvertTo-Json -Depth 8 -Compress))) | Out-Null
    $s = Field 'powerSwitch'
    $out[$locale][$case.case] = @{ enabled = $s.Enabled; on = $s.Checked
      then = @((Field 'powerAction').Items | ForEach-Object { $CH.GetField('Value', $flags).GetValue($_) })
      rows = (Field 'powerAfter').Enabled; picks = (Field 'powerAction').Enabled
      unavailable = (Field 'powerUnavailable').Text; shown = (Field 'powerUnavailable').Visible
      card = (Field 'powerCard').Enabled }
  }
  $script:form.Dispose()
}
[IO.File]::WriteAllText((Join-Path $env:CAR_WORK 'result.json'), ($out | ConvertTo-Json -Depth 6 -Compress), $utf8)
"""


def options(reasons: list) -> dict:
    """The core's `power-action` answer with nothing armed and each action's reason (None: offered)."""
    return {"view": {"armed": None, "shown": None, "last": None},
            "actions": [{"value": value, "available": reason is None, "reason": reason}
                        for value, reason in zip(("sleep", "hibernate", "shut_down"), reasons)],
            "managed": False, "upgrade_pending": False}


CASES = {
    "turned off": options([REASON, REASON, REASON]),
    # Never both from one core; if a core said so, the variable is what is said.
    "turned off and no privilege": options([REASON, "no_privilege", REASON]),
    "no privilege": options(["no_privilege"] * 3),
    "every action offered": options([None, None, None]),
}


@unittest.skipUnless(CSC.is_file() and POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class BuiltCardTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.folder = tempfile.TemporaryDirectory()
        work = Path(cls.folder.name)
        exe = compile_window(work)
        (work / "schema.json").write_text(json.dumps(settings.describe(), ensure_ascii=False), encoding="utf-8")
        (work / "settings.json").write_text(json.dumps(settings.defaults(), ensure_ascii=False), encoding="utf-8")
        for locale in ("en", "ko"):
            (work / ("strings-%s.json" % locale)).write_text(json.dumps(reply(locale), ensure_ascii=False),
                                                             encoding="utf-8")
        (work / "options.json").write_text(json.dumps([{"case": case, "options": answer}
                                                       for case, answer in CASES.items()]), encoding="utf-8")
        cls.answer = run_probe(PROBE, work, 600, CAR_EXE=str(exe))

    @classmethod
    def tearDownClass(cls):
        cls.folder.cleanup()

    def test_it_is_offered_nothing_and_told_why_once_in_each_language(self):
        for locale in ("en", "ko"):
            for case in ("turned off", "turned off and no privilege"):
                with self.subTest(locale=locale, case=case):
                    state = self.answer[locale][case]
                    self.assertEqual(state["then"], [])
                    self.assertEqual(state["unavailable"], l10n._read(locale)[KEY])
                    self.assertFalse(state["enabled"])
                    self.assertFalse(state["on"])
                    self.assertFalse(state["rows"])
                    self.assertFalse(state["picks"])
                    self.assertTrue(state["card"], "the card is not an administrator's: only its rows are greyed")

    def test_the_other_answers_are_said_as_before(self):
        for locale in ("en", "ko"):
            with self.subTest(locale):
                words = l10n._read(locale)
                self.assertEqual(self.answer[locale]["no privilege"]["unavailable"], words["power.unavailable.privilege"])
                offered = self.answer[locale]["every action offered"]
                self.assertEqual(offered["then"], ["sleep", "hibernate", "shut_down"])
                self.assertEqual(offered["unavailable"], "")
                self.assertTrue(offered["enabled"])


if __name__ == "__main__":
    unittest.main()
