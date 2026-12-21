r"""v0.6.27-beta.2 (seat tl): the Timeline dialog says why a Goal try was taken back, and only in the advanced edition.

The Timeline lists each event of a recovery's journal with its code and the state it moved to; the journal's own reason
was never shown. Goal continuation, tried where M2b was not measured (#70, DECISIONS.md "Goal continuation on unmeasured
engines", BETA1-PLAN "Left"), takes its continuation back when Codex did not take it in time: the journal's `withdraw`
with the reason `channel_not_taken`. Its words exist in all 22 languages (the core's `reason.channel_not_taken`, in every
catalog since seat catjson moved it there from car-words' beta.rs); the advanced window carries
them as `page.timeline.channel_not_taken` (src/advanced/src/.../locales) and writes them in that line's Detail cell
(src/advanced/gui/AdvancedTimeline.cs, the `TimelineLineWritten` point of src/gui/Dashboard.cs).

One probe, compiled with the standard window's sources and again with the advanced overlay's: it builds the Timeline
dialog (BuildTimeline, never shown) for the same journal in every one of the 22 languages and reads each line's three cells.
The standard window's lines must be what v0.6.26 shows - the time, the event's words, the state's words - for every event,
the take-back included; the advanced window's differ in that one cell and nowhere else.

GUI test module (it builds a window, never shown): run on its own, through gui_lock.sh.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
for _path in (str(ROOT / "src"), str(ROOT / "tests")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

import guiscan  # noqa: E402
from codex_auto_resume import l10n  # noqa: E402

CSC = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET" / "Framework64" / "v4.0.30319" / "csc.exe"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
OVERLAY = ROOT / "src" / "advanced" / "gui" / "window.sources"
ADVANCED_LOCALES = next(iter(sorted((ROOT / "src" / "advanced" / "src").glob("*/locales"))))
KEY = "page.timeline.channel_not_taken"

# One recovery's journal as the Timeline reads it (control/records.py `timeline`): the take-back among its neighbours, and
# the three that look like it and are not - the same event with another reason or none, and the same reason on another event.
EVENTS = [
    {"at": 1.8e9 + 0, "code": "detected", "reason": None, "to_code": "scheduled"},
    {"at": 1.8e9 + 60, "code": "claim", "reason": None, "to_code": "submission_claimed"},
    {"at": 1.8e9 + 120, "code": "submitted", "reason": None, "to_code": "submitted"},
    {"at": 1.8e9 + 270, "code": "withdraw", "reason": "channel_not_taken", "to_code": "withdrawing"},
    {"at": 1.8e9 + 330, "code": "withdraw", "reason": "cancel", "to_code": "withdrawing"},
    {"at": 1.8e9 + 390, "code": "withdraw", "reason": None, "to_code": "withdrawing"},
    {"at": 1.8e9 + 450, "code": "release_claim", "reason": "channel_not_taken", "to_code": "waiting_reset"},
    {"at": 1.8e9 + 510, "code": "withdraw", "reason": "channel_not_taken_", "to_code": "withdrawing"},
    {"at": 1.8e9 + 570, "code": "withdraw", "reason": "Channel_Not_Taken", "to_code": None},
]
TAKEN_BACK = 3

PROBE = r"""
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Windows.Forms;

namespace CodexAutoResume
{
    internal static class TimelineReasonProbe
    {
        [STAThread]
        internal static int Main(string[] argv)
        {
            Application.SetUnhandledExceptionMode(UnhandledExceptionMode.ThrowException);
            var said = new Dictionary<string, object>();
            int code = 0;
            try
            {
                Application.EnableVisualStyles();
                Application.SetCompatibleTextRenderingDefault(false);
                Palette.AdoptDesign("soft");
                Palette.Adopt("light");
                SettingsForm.TimelineReasonRun(argv[1], said);
            }
            catch (Exception e) { said["error"] = e.ToString(); code = 3; }
            File.WriteAllText(argv[0], Json.Write(said), new UTF8Encoding(false));
            return code;
        }
    }

    internal sealed partial class SettingsForm
    {
        internal static void TimelineReasonRun(string dir, Dictionary<string, object> said)
        {
            string nowhere = Path.Combine(dir, "nowhere");
            var events = Json.Parse(File.ReadAllText(Path.Combine(dir, "events.json"), Encoding.UTF8)) as List<object>;
            var snapshot = Json.Parse(File.ReadAllText(Path.Combine(dir, "snapshot.json"), Encoding.UTF8)) as Dictionary<string, object>;
            var row = ((List<object>)snapshot["pending"])[0] as Dictionary<string, object>;
            var locales = Json.Parse(File.ReadAllText(Path.Combine(dir, "locales.json"), Encoding.UTF8)) as List<object>;
            foreach (object each in locales)
            {
                string locale = (string)each;
                var strings = Json.Parse(File.ReadAllText(Path.Combine(dir, "strings-" + locale + ".json"), Encoding.UTF8)) as Dictionary<string, object>;
                using (var form = new SettingsForm(new PersistentBridge(nowhere, new Bridge(nowhere)), strings, null))
                {
                    form.auditing = true;
                    form.TopLevel = false;
#if ADVANCED
                    string words = Path.Combine(dir, "words-" + locale + ".json");
                    // A window this edition has not answered yet has no words (Word falls back to English).
                    if (File.Exists(words))
                        form.advancedWords = Json.Parse(File.ReadAllText(words, Encoding.UTF8)) as Dictionary<string, object>;
#endif
                    var lines = new List<object>();
                    using (Form dialog = form.BuildTimeline(row, events, null))
                    {
                        foreach (ListViewItem item in form.timelineList.Items)
                        {
                            var cells = new List<object>();
                            foreach (ListViewItem.ListViewSubItem cell in item.SubItems) cells.Add(cell.Text);
                            lines.Add(cells);
                        }
                    }
                    said[locale] = lines;
                }
            }
        }
    }
}
"""


def build(work: Path, name: str, overlay: bool) -> Path:
    exe = work / name
    sources = [str(path) for path in guiscan.sources()]
    if overlay:
        for line in OVERLAY.read_text(encoding="utf-8").splitlines():
            line = line.split("#", 1)[0].strip()
            if line and not line.startswith("["):
                sources.append(str(ROOT / line))
    probe = work / (name + ".cs")
    probe.write_text(PROBE, encoding="utf-8")
    built = subprocess.run([str(CSC), "/nologo", "/target:winexe", "/platform:x64", "/out:" + str(exe),
                            "/main:CodexAutoResume.TimelineReasonProbe", "/win32manifest:" + str(ROOT / "src" / "gui" / "app.manifest"),
                            *(["/define:ADVANCED"] if overlay else []),
                            "/reference:System.dll", "/reference:System.Drawing.dll", "/reference:System.Windows.Forms.dll",
                            *sources, str(probe)],
                           capture_output=True, timeout=600, creationflags=NO_WINDOW)
    if built.returncode != 0:
        raise AssertionError("the probe did not build: " + built.stdout.decode("mbcs", "replace")[-3000:])
    return exe


def run(exe: Path, work: Path, out: str) -> dict:
    """The probe's answer, in a Codex home, a LOCALAPPDATA and an engine of nowhere (never the real ones)."""
    nowhere = work / "nowhere-env"
    environment = dict(os.environ, CODEX_HOME=str(nowhere / "codex"), LOCALAPPDATA=str(nowhere / "local"),
                       CODEX_AUTO_RESUME_CODEX_EXE=str(nowhere / "no-codex.exe"), CAR_NO_REAL_ENGINE="1",
                       CAR_NO_REAL_POWER="1", CAR_NO_REAL_LAUNCH="1", CAR_NO_REAL_PROCESSES="1",
                       CAR_NO_REAL_SECRETS="1", CAR_NO_REAL_NETWORK="1",
                       CAR_NO_REAL_REGISTRY=str(nowhere / "registry"), CAR_NO_REAL_TOAST=str(nowhere / "toast.txt"),
                       CAR_NO_REAL_IPC="1")
    environment.pop("CODEX_AR_STILL_READY", None)
    result = work / out
    done = subprocess.run([str(exe), str(result), str(work)], capture_output=True, timeout=600,
                          creationflags=NO_WINDOW, env=environment)
    answer = json.loads(result.read_text(encoding="utf-8")) if result.is_file() else {}
    if done.returncode != 0 or "error" in answer:
        raise AssertionError("the probe failed (exit %d): %s" % (done.returncode, answer.get("error")))
    return answer


def advanced_catalog(locale: str) -> dict:
    return json.loads((ADVANCED_LOCALES / ("%s.json" % locale)).read_text(encoding="utf-8"))


@unittest.skipUnless(os.name == "nt" and CSC.is_file(), "needs Windows and the in-box C# compiler")
class TimelineReasonTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        from test_gui_layout import fullest_snapshot
        cls.folder = tempfile.TemporaryDirectory(prefix="car-timeline-reason-")
        work = Path(cls.folder.name)
        (work / "events.json").write_text(json.dumps(EVENTS), encoding="utf-8")
        (work / "snapshot.json").write_text(json.dumps(fullest_snapshot(1.8e9), ensure_ascii=False), encoding="utf-8")
        (work / "locales.json").write_text(json.dumps(list(l10n.LOCALES)), encoding="utf-8")
        for locale in l10n.LOCALES:
            reply = {"ok": True, "language": locale, "strings": l10n.catalog(locale), "endonyms": dict(l10n.ENDONYMS),
                     "preference": locale, "system_language": locale}
            (work / ("strings-%s.json" % locale)).write_text(json.dumps(reply, ensure_ascii=False), encoding="utf-8")
            words = {key: value for key, value in advanced_catalog(locale).items() if key.startswith(("page.", "name.", "state."))}
            (work / ("words-%s.json" % locale)).write_text(json.dumps(words, ensure_ascii=False), encoding="utf-8")
        cls.standard = run(build(work, "TimelineStandard.exe", False), work, "standard.json")
        cls.advanced = run(build(work, "TimelineAdvanced.exe", True), work, "advanced.json")
        # The advanced window before this edition has answered: no words at all.
        for locale in l10n.LOCALES:
            (work / ("words-%s.json" % locale)).unlink()
        cls.unanswered = run(build(work, "TimelineUnanswered.exe", True), work, "unanswered.json")

    @classmethod
    def tearDownClass(cls):
        cls.folder.cleanup()

    def expected(self, locale: str) -> list:
        """What v0.6.26 shows: the time, the event's words and the state it moved to, in the words of the lists."""
        from codex_auto_resume import l10n as words
        strings = words.catalog(locale)
        lines = []
        for event in EVENTS:
            to = event["to_code"]
            state = "" if to is None else strings.get("code." + to, to.replace("_", " "))
            lines.append([strings.get("event." + event["code"], event["code"]), state])
        return lines

    def test_the_standard_window_shows_every_line_as_v0_6_26_does_the_take_back_included(self):
        self.assertEqual(sorted(self.standard), sorted(l10n.LOCALES))
        for locale in l10n.LOCALES:
            with self.subTest(locale=locale):
                lines = self.standard[locale]
                self.assertEqual(len(lines), len(EVENTS))
                self.assertEqual([line[1:] for line in lines], self.expected(locale))
                self.assertNotIn(advanced_catalog(locale)[KEY], [cell for line in lines for cell in line],
                                 "the standard window has no word of the take-back's reason")

    def test_the_advanced_window_says_why_in_that_one_cell_and_changes_no_other(self):
        for locale in l10n.LOCALES:
            with self.subTest(locale=locale):
                standard, advanced = self.standard[locale], self.advanced[locale]
                self.assertEqual(len(advanced), len(standard))
                for index, (was, now) in enumerate(zip(standard, advanced)):
                    if index == TAKEN_BACK:
                        self.assertEqual(now[:2], was[:2], "the time and the event's words stay")
                        self.assertEqual(now[2], advanced_catalog(locale)[KEY])
                        self.assertNotEqual(now[2], was[2])
                    else:
                        self.assertEqual(now, was, "line %d: only the take-back's Detail cell differs" % index)

    def test_every_language_says_it_in_its_own_words(self):
        english = advanced_catalog("en")[KEY]
        for locale in l10n.LOCALES:
            with self.subTest(locale=locale):
                said = self.advanced[locale][TAKEN_BACK][2]
                self.assertTrue(said.strip())
                if locale != "en":
                    self.assertNotEqual(said, english, "English left in %s" % locale)

    def test_a_window_this_edition_has_not_answered_yet_says_it_in_english(self):
        english = advanced_catalog("en")[KEY]
        for locale in l10n.LOCALES:
            with self.subTest(locale=locale):
                self.assertEqual(self.unanswered[locale][TAKEN_BACK][2], english)
                self.assertEqual([line for index, line in enumerate(self.unanswered[locale]) if index != TAKEN_BACK],
                                 [line for index, line in enumerate(self.standard[locale]) if index != TAKEN_BACK])


class SourceTests(unittest.TestCase):
    def test_the_dialog_asks_the_point_once_for_each_event_line_and_no_receipt(self):
        body = guiscan.member_body("SettingsForm", "BuildTimeline")
        self.assertEqual(body.count("TimelineLineWritten(item, line);"), 1)
        events, receipts = body.split("if (receipts != null)", 1)
        self.assertIn("TimelineLineWritten(item, line);", events)
        self.assertNotIn("TimelineLineWritten", receipts)

    def test_the_point_has_a_body_only_in_the_advanced_overlay(self):
        bodies = [path for path in sorted((ROOT / "src" / "gui").glob("*.cs"))
                  if re.search(r"partial void TimelineLineWritten\([^)]*\)\s*\{", path.read_text(encoding="utf-8"))]
        self.assertEqual(bodies, [])
        overlay = (ROOT / "src" / "advanced" / "gui" / "AdvancedTimeline.cs").read_text(encoding="utf-8")
        self.assertRegex(overlay, r"partial void TimelineLineWritten\(Dictionary<string, object> item, ListViewItem line\)\s*\{")
        self.assertIn("src/advanced/gui/AdvancedTimeline.cs", OVERLAY.read_text(encoding="utf-8"))

    def test_the_fallback_is_the_english_catalog_s_sentence(self):
        overlay = (ROOT / "src" / "advanced" / "gui" / "AdvancedTimeline.cs").read_text(encoding="utf-8")
        fallback = re.search(r'ChannelNotTakenWords =\s*"([^"]+)";', overlay).group(1)
        self.assertEqual(fallback, advanced_catalog("en")[KEY])

    def test_the_page_word_is_the_core_s_reason_in_every_language(self):
        """The advanced page's word is the core's own sentence for the reason, never a second wording: the standard
        catalog's `reason.channel_not_taken` (here since seat catjson; car-words embeds the same, test_catalog_copies)."""
        for locale in l10n.LOCALES:
            with self.subTest(locale=locale):
                self.assertEqual(advanced_catalog(locale)[KEY], l10n.catalog(locale)["reason.channel_not_taken"])


if __name__ == "__main__":
    unittest.main()
