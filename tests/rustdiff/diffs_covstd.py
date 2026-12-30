"""The standard crates' code no diff reached, held to v0.6.26.

Group 1, car-watcher - what a person sees and presses on a real install:

* `NoticeActionDiff`: a card's button (runtime/app.py `App._notice_action` -> `notifier.activate`, car-watcher
  surface.rs `activate` / `activate_with`). The tag's own `App` on a copy of the golden installation (five
  conversations, two interruptions still waiting) against car-watcher's App on another copy through car-harness
  `app.new` / `app.notice_action`: every kind of URI (a page, the Codex link, the chat, a cancel of a waiting, a
  finished and an unknown interruption, a power stop, malformed ones), the Dashboard's and the chat's openers answering
  True, False or raising, the card hosted or not, Windows allowing a card or not, the card switched off, four languages.
  Equal: the one word, every log line, what each opener was asked, every toast PowerShell was handed (script and
  values), the notices the card inbox holds, and the interruptions' rows afterwards.
* `WatcherNoticeDiff`: a notice about the watcher itself (`_show_watcher_notice`, `_watcher_notice(final=True)` and
  `_watcher_notice` on the watcher's queue; car-watcher notices.rs `Route::watcher_notice`, `Route::deliver`,
  `deliver`, `WatcherNotices::notice`, toasts.rs `Toasts::new`) through car-harness `app.watcher_notice`: the memory
  guard's, the power action's five (raised whatever the switches say), the advanced plug's, an unknown event, under
  the defaults, the notifications switch off, the card off, the card hosted, Windows refusing a card. Equal: shown or
  not (or the class raised), the toasts with their words, the inbox's notices.

Group 2, car-codex: an advisory of the registry in force (standing.rs `in_range`) is reached by compatdata.py's two
documents "advisories in force" and "an advisory below a prerelease", which diffs_codex_compat_registry and
diffs_codex_compat_io run (the two advisory documents compatdata had are refused by both readers, so no advisory was
ever in force there).

Group 3, car-machine: `IdsEdgesDiff`, an interruption's or a stalled turn's identity holding a NaN or an infinity
anywhere, which the tag's `json.dumps(..., allow_nan=False)` refuses with ValueError (ids.rs `json_error`).

Both sides: the engine path at a missing codex.exe, CAR_NO_REAL_* as the run has them, PowerShell and the presence
probes the test's (nothing is raised on this PC), SystemRoot a scratch folder (no explorer.exe: the Codex link is never
opened), the Dashboard and the chat never started (the openers are the test's).
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess

from rustdiff import bridgeworld, core, diffs, intended, reference
from rustdiff.leaves import Leaves

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
THREAD = "11111111-1111-7111-8111-111111111111"
WAITING = "7" * 64          # waiting_reset in the golden installation
BACKOFF = "8" * 64          # waiting_backoff
FINISHED = "1" * 64         # recovered
UNKNOWN = "9" * 64
ALLOWED = {"notification_state": 5, "notification_mode": 0, "app_notifications": 0, "screen_reader": False,
           "remote_session": False, "session_locked": False}
LOCKED = dict(ALLOWED, session_locked=True)
OFF_FOR_APP = dict(ALLOWED, app_notifications=1)     # this app's switch off under Settings > Notifications
QUIET = dict(ALLOWED, notification_state=6, notification_mode=1)
LANGUAGES = ("en", "ko", "de", "zh-TW")
PREFIX = re.compile(r"^\[\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}\] ")

# The reference side. Each case: a copy of the golden installation (`home`), the settings laid over its own, the
# language, the openers' answers, the presence, whether the card is hosted, and the URI (by kind; the tag's own
# notice_uris / codex_link make it, and hand it to the Rust side in the output).
ACTION = r'''
import dataclasses, json, logging, os, sqlite3, sys
from pathlib import Path

spec = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
os.environ["SystemRoot"] = spec["system_root"]
from codex_auto_resume import config, l10n, notifier, notify, pwsh, settings as policy
from codex_auto_resume import codex_link, notice_uris
from codex_auto_resume.runtime import app as app_mod
from codex_auto_resume.ui import tray


class Lines(logging.Handler):
    def __init__(self):
        super().__init__()
        self.lines = []

    def emit(self, record):
        self.lines.append(record.getMessage())


def uri_of(made):
    kind, arg = made
    if kind == "open":
        return notice_uris.open_uri(arg)
    if kind == "cancel":
        return notice_uris.cancel_uri(arg)
    if kind == "power":
        return notice_uris.power_stop_uri(arg)
    if kind == "codex":
        return codex_link.codex_thread_uri(arg)
    if kind == "chat":
        return codex_link.chat_uri(arg)
    return arg


def rows(home):
    connection = sqlite3.connect(Path(home) / "config" / "state.sqlite")
    try:
        return [list(row) for row in connection.execute(
            "SELECT interruption_id, state, cancel_requested FROM interruptions ORDER BY interruption_id")]
    finally:
        connection.close()


out = []
for case in spec["cases"]:
    os.environ[l10n.ENV_LANG] = case["lang"]
    home = Path(case["home"])
    paths = config.Paths(home)
    if case.get("settings"):
        policy.update(paths.settings_file, case["settings"])
    asked, runs = [], []

    def opener(name):
        def open_(where, what=None):
            asked.append([name, what])
            answer = case["answers"].get(name, True)
            if answer in ("ValueError", "OSError"):
                raise {"ValueError": ValueError, "OSError": OSError}[answer]("the test's opener")
            return answer
        return open_

    tray.open_dashboard = opener("open_dashboard")
    tray.open_chat = opener("open_chat")
    pwsh.executable = lambda: "C:\\no\\powershell.exe"
    pwsh.run = lambda script, values, timeout=None: runs.append([script, dict(values), timeout]) or 0
    notifier._presence = lambda: dict(case["presence"])
    app = app_mod.App(paths, codex_home=case["codex"], enable_logging=False)
    caught = Lines()
    app.logger.addHandler(caught)
    app.logger.setLevel(logging.INFO)
    if case.get("attached"):
        app._inbox.attach(lambda: True)
    uri = uri_of(case["uri"])
    try:
        result, raised = app._notice_action(uri), None
    except Exception as exc:
        result, raised = None, type(exc).__name__
    notices = [json.loads(json.dumps(dataclasses.asdict(each))) for each in app._inbox.take()]
    out.append({"uri": uri, "result": result, "raised": raised, "lines": caught.lines, "asked": asked,
                "runs": runs, "notices": notices, "rows": rows(home)})
sys.stdout.write(json.dumps(out, ensure_ascii=False))
'''

WATCHER = r'''
import dataclasses, json, logging, os, sys, time
from pathlib import Path

spec = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
os.environ["SystemRoot"] = spec["system_root"]
from codex_auto_resume import config, l10n, notifier, pwsh, settings as policy
from codex_auto_resume.runtime import app as app_mod

out = []
for case in spec["cases"]:
    os.environ[l10n.ENV_LANG] = case["lang"]
    paths = config.Paths(Path(case["home"]))
    if case.get("settings"):
        paths.state_dir.mkdir(parents=True, exist_ok=True)
        policy.update(paths.settings_file, case["settings"])
    runs = []
    pwsh.executable = lambda: "C:\\no\\powershell.exe"
    pwsh.run = lambda script, values, timeout=None: runs.append([script, dict(values), timeout]) or 0
    notifier._presence = lambda: dict(case["presence"])
    app = app_mod.App(paths, codex_home=case["codex"], enable_logging=False)
    if case.get("attached"):
        app._inbox.attach(lambda: True)
    shown, raised = None, None
    try:
        if case["via"] == "show":
            shown = app._show_watcher_notice(case["event"], dict(case["detail"]), final=case.get("final", False))
        elif case["via"] == "final":
            app._watcher_notice(case["event"], dict(case["detail"]), final=True)
        else:
            app._watcher_notice(case["event"], dict(case["detail"]))
            until = time.monotonic() + case["wait"]
            while not runs and time.monotonic() < until:
                time.sleep(0.02)
    except Exception as exc:
        raised = type(exc).__name__
    notices = [json.loads(json.dumps(dataclasses.asdict(each))) for each in app._inbox.take()]
    out.append({"shown": shown, "raised": raised, "runs": runs, "notices": notices})
sys.stdout.write(json.dumps(out, ensure_ascii=False))
'''


def action_cases() -> list[dict]:
    """Every press, in English; the presses that speak (a cancel, a refusal, a power stop) in the other languages too."""
    base = [
        {"uri": ["open", "pending"]},
        {"uri": ["open", "history"], "answers": {"open_dashboard": False}},
        {"uri": ["open", "overview"], "answers": {"open_dashboard": "ValueError"}},
        {"uri": ["open", "pending"], "answers": {"open_dashboard": "OSError"}},
        {"uri": ["open", "pending"], "answers": {"open_dashboard": 1}},
        {"uri": ["raw", "codex-auto-resume:open?page=nowhere"]},
        {"uri": ["codex", THREAD]},
        {"uri": ["chat", THREAD]},
        {"uri": ["chat", THREAD], "answers": {"open_chat": False}},
        {"uri": ["chat", THREAD], "answers": {"open_chat": "ValueError"}},
        {"uri": ["chat", THREAD], "answers": {"open_chat": "OSError"}},
        {"uri": ["cancel", WAITING]},
        {"uri": ["cancel", BACKOFF], "attached": True},
        {"uri": ["cancel", WAITING], "attached": True, "presence": LOCKED},
        {"uri": ["cancel", WAITING], "attached": True, "presence": OFF_FOR_APP},
        {"uri": ["cancel", BACKOFF], "attached": True, "presence": QUIET},
        {"uri": ["cancel", WAITING], "attached": True, "settings": {"notification_card": False}},
        {"uri": ["cancel", WAITING], "settings": {"notifications": False}},
        {"uri": ["cancel", WAITING], "settings": {"notices_stay": ["cancelled"]}, "attached": True},
        {"uri": ["cancel", FINISHED]},
        {"uri": ["cancel", UNKNOWN]},
        {"uri": ["raw", "codex-auto-resume:cancel?i=zz"]},
        {"uri": ["power", "0123456789abcdef"]},
        {"uri": ["power", "0123456789abcdef"], "attached": True},
        {"uri": ["raw", "codex-auto-resume:power-stop?n=xyz"]},
        {"uri": ["raw", ""]},
        {"uri": ["raw", "https://example.invalid/"]},
        {"uri": ["raw", "codex-auto-resume:unknown"]},
    ]
    cases = [dict(case, lang="en") for case in base]
    for language in LANGUAGES[1:]:
        for case in base:
            if case["uri"][0] in ("cancel", "power", "chat"):
                cases.append(dict(case, lang=language))
    return cases


EVENTS = [
    ("memory_warning", {"used": 2 * 1024 ** 3, "limit": 1024 ** 3}),
    ("memory_stopped", {"used": 2 * 1024 ** 3, "limit": 1024 ** 3}),
    # Without until both sides read the wall clock, sometimes a minute apart.
    ("power_grace", {"action": "sleep", "until": 1_790_000_600.0, "nonce": "0123456789abcdef"}),
    ("power_now", {"action": "shut_down"}),
    ("power_failed", {"action": "hibernate"}),
    ("power_not_met", {"action": "sleep"}),
    ("power_stopped", {"action": "sleep"}),
    ("update_offered", {"version": "9.9.9", "prerelease": False}),
    ("account_changed", {"count": 2}),
    ("accounts_exhausted", {"why": "all_at_limit"}),
    ("near_limit", {"minutes": 300, "percent": 90, "reset_at": None, "kind": None}),
    ("python_returned", {}),
    ("restart_gave_up", {}),
    ("after_sleep", {"slept": 7200, "count": 2}),
    ("no_such_event", {}),
]


def watcher_cases() -> list[dict]:
    cases = []
    for event, detail in EVENTS:
        for settings, attached, presence, final in (
                ({}, False, ALLOWED, False),
                ({}, True, ALLOWED, False),
                ({}, True, LOCKED, False),
                ({}, True, OFF_FOR_APP, False),
                ({}, True, ALLOWED, True),
                ({"notifications": False}, True, ALLOWED, False),
                ({"notification_card": False}, True, ALLOWED, False),
                ({"notices_stay": ["memory", "power", "after_sleep"]}, True, ALLOWED, False)):
            cases.append({"event": event, "detail": detail, "settings": settings, "attached": attached,
                          "presence": presence, "final": final, "via": "show", "lang": "en"})
    for language in LANGUAGES:
        for event, detail in EVENTS[:3]:
            cases.append({"event": event, "detail": detail, "settings": {}, "attached": False, "presence": ALLOWED,
                          "final": False, "via": "show", "lang": language})
    # `_watcher_notice` itself: a final one at once, and the queue (each shows a toast, so the wait ends at it).
    for event, detail in (EVENTS[0], EVENTS[3], ("no_such_event", {})):
        cases.append({"event": event, "detail": detail, "settings": {}, "attached": False, "presence": ALLOWED,
                      "via": "final", "lang": "en"})
    for event, detail in (EVENTS[0], EVENTS[2]):
        cases.append({"event": event, "detail": detail, "settings": {}, "attached": False, "presence": ALLOWED,
                      "via": "queue", "wait": 15, "lang": "en"})
    return cases


def notice_value(value):
    """A Notice as car-surface's `to_value` hands it, in the shape `dataclasses.asdict` gives the tag's: its actions
    and content as lists of pairs, content's pairs sorted by name (notifier._frozen)."""
    if not isinstance(value, dict):
        return value
    fields = dict(value)
    content = fields.get("content")
    if isinstance(content, dict):
        fields["content"] = [[name, content[name]] for name in sorted(content)]
    return json.loads(json.dumps(fields))


class _Pipe:
    """`car-harness serve` whose questions back (`{"ask": name, "args": [...]}`) the test answers (appproxy's framing)."""

    def __init__(self, environment):
        self.process = subprocess.Popen([str(core.binary("car-harness")), "serve"], stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=environment,
                                        creationflags=NO_WINDOW)
        self.next_id = 0

    def request(self, call, asks=None, **fields):
        self.next_id += 1
        self.process.stdin.write((json.dumps(dict(fields, id=self.next_id, call=call), ensure_ascii=True)
                                  + "\n").encode("utf-8"))
        self.process.stdin.flush()
        while True:
            line = self.process.stdout.readline()
            if not line:
                raise AssertionError("car-harness ended (exit %s)" % self.process.poll())
            parsed = json.loads(line)
            if "ask" not in parsed:
                break
            try:
                out = {"value": (asks or {})[parsed["ask"]](*parsed.get("args", []))}
            except Exception as exc:
                out = {"raise": type(exc).__name__}
            self.process.stdin.write((json.dumps(out, ensure_ascii=True) + "\n").encode("utf-8"))
            self.process.stdin.flush()
        reply = parsed["reply"]
        if not reply.get("ok"):
            raise AssertionError("car-harness refused %s: %s" % (call, reply.get("error")))
        return reply.get("value")

    def close(self):
        try:
            self.process.stdin.close()
            self.process.wait(timeout=30)
        finally:
            if self.process.poll() is None:
                self.process.kill()


def interruption_rows(home: Path) -> list:
    connection = sqlite3.connect(home / "config" / "state.sqlite")
    try:
        return [list(row) for row in connection.execute(
            "SELECT interruption_id, state, cancel_requested FROM interruptions ORDER BY interruption_id")]
    finally:
        connection.close()


def timed(answer: dict) -> dict:
    """A toast run's timeout as a float on both sides (the tag hands `notify.TIMEOUT_SECONDS`, an int; car-harness's
    stand-in PowerShell hands back the Duration it was given, in seconds)."""
    runs = answer.get("runs")
    if isinstance(runs, list):
        answer = dict(answer, runs=[[run[0], run[1], None if run[2] is None else float(run[2])] for run in runs])
    return answer


def write_settings(home: Path, values: dict) -> None:
    """The settings laid over the home's own, as `settings.update` writes them (read, merged, written back)."""
    path = home / "config" / "settings.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    try:
        held = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        held = {}
    held.update(values)
    path.write_text(json.dumps(held, indent=2, sort_keys=True), encoding="utf-8")


class _Both(diffs.Base):
    def environment(self, language: str, system_root: Path) -> dict:
        environment = reference.scratch_environment(self.profile("rust-%s" % language))
        environment.update({"CODEX_AUTO_RESUME_LANG": language, "SystemRoot": str(system_root),
                            "CAR_NO_REAL_ENGINE": "1"})
        return environment

    def compare(self, number, case, mine, theirs):
        """One case's two answers; a difference is kept, and every one is said at the end (`settle`)."""
        mine, theirs = timed(mine), timed(theirs)
        if diffs.encode(mine) != diffs.encode(theirs):
            apart = {field: [theirs.get(field), mine.get(field)] for field in sorted(set(mine) | set(theirs))
                     if diffs.encode(mine.get(field)) != diffs.encode(theirs.get(field))}
            self.__dict__.setdefault("apart", []).append(
                "case %d differs\n  case  %s\n  [reference, rust] by field  %s" % (
                    number, json.dumps(case, ensure_ascii=False), json.dumps(apart, ensure_ascii=False)[:3000]))

    def settle(self, total):
        apart = self.__dict__.get("apart", [])
        if apart:
            self.fail("%d of %d cases differ\n%s" % (len(apart), total, "\n".join(apart[:6])))


class NoticeActionDiff(_Both):
    def test_card_presses(self):
        cases = action_cases()
        golden = bridgeworld.installation(self.profile("golden") / "ws")
        system_root = self.profile("SystemRoot")
        homes = self.profile("homes")
        for number, case in enumerate(cases):
            for side in ("py", "rs"):
                shutil.copytree(golden.parent, homes / ("%s-%d" % (side, number)))
        spec = self.profile("spec") / "spec.json"
        spec.write_text(json.dumps({"system_root": str(system_root), "cases": [
            dict(case, home=str(homes / ("py-%d" % number) / "home"), codex=str(homes / ("py-%d" % number) / "codex"),
                 answers=case.get("answers", {}), presence=case.get("presence", ALLOWED))
            for number, case in enumerate(cases)]}), encoding="utf-8")
        made = reference.run(ACTION, str(spec), profile=self.profile("reference"))
        self.assertEqual(made.returncode, 0, made.stderr[-4000:].decode("utf-8", "replace"))
        expected = json.loads(made.stdout.decode("utf-8"))
        logs = self.profile("logs")
        pipes = {}
        try:
            for number, case in enumerate(cases):
                language = case["lang"]
                if language not in pipes:
                    pipes[language] = _Pipe(self.environment(language, system_root))
                pipe = pipes[language]
                session = number + 1
                home = homes / ("rs-%d" % number) / "home"
                if case.get("settings"):
                    write_settings(home, case["settings"])
                log_file = logs / ("app-%d.log" % number)
                made_app = pipe.request("app.new", session=session, home=str(home), project_root=str(core.ROOT),
                                        codex_home=str(home.parent / "codex"), managed={}, log_file=str(log_file))
                self.assertNotIn("raised", made_app, made_app)
                seen = len(log_file.read_text(encoding="utf-8").splitlines()) if log_file.exists() else 0
                if case.get("attached"):
                    pipe.request("app.inbox", session=session, op="attach")
                asked = []
                answers = case.get("answers", {})

                def opener(name):
                    def open_(_where, what):
                        asked.append([name, what])
                        answer = answers.get(name, True)
                        if answer in ("ValueError", "OSError"):
                            raise {"ValueError": ValueError, "OSError": OSError}[answer]("the test's opener")
                        return answer
                    return open_

                answer = pipe.request("app.notice_action", asks={"open_dashboard": opener("open_dashboard"),
                                                                 "open_chat": opener("open_chat")},
                                      session=session, uri=expected[number]["uri"],
                                      presence=case.get("presence", ALLOWED), powershell=True, times=[])
                taken = pipe.request("app.inbox", session=session, op="take")
                pipe.request("app.close", session=session)
                lines = log_file.read_text(encoding="utf-8").splitlines() if log_file.exists() else []
                mine = {"uri": expected[number]["uri"], "result": answer.get("result"), "raised": answer.get("raised"),
                        "lines": answer.get("lines", []) + [PREFIX.sub("", line) for line in lines[seen:]], "asked": asked,
                        "runs": answer.get("runs", []),
                        "notices": [notice_value(each) for each in taken.get("notices", [])],
                        "rows": interruption_rows(home)}
                self.compare(number, case, mine, expected[number])
        finally:
            for pipe in pipes.values():
                pipe.close()
        self.settle(len(cases))
        # The cases reach what they are for: every word a press can say but `stopped` (no power action is armed on a
        # scratch home), a toast and a card announced, a row cancelled.
        words = {each["result"] for each in expected}
        self.assertLessEqual({"opened", "not_installed", "not_opened", "cancelled", "already_finished", "refused",
                              "failed", "ignored"}, words, words)
        self.assertTrue(any(each["runs"] for each in expected) and any(each["notices"] for each in expected))
        self.assertTrue(any(each["rows"] != expected[0]["rows"] for each in expected), "no interruption was cancelled")
        diffs.RECORD.append("NoticeActionDiff: %d presses, equal" % len(cases))


class WatcherNoticeDiff(_Both):
    def check_grace_card(self, notices, toast):
        """A change of route must preserve the whole warning, including the local clock and both actions."""
        from xml.etree import ElementTree

        root = ElementTree.fromstring(toast[0][1]["XML"])
        title, line, origin = [node.text for node in root.findall("./visual/binding/text")]
        actions = [[node.attrib["content"], node.attrib["arguments"]] for node in root.findall("./actions/action")]
        click = root.attrib["launch"]
        stays = root.get("scenario") == "reminder"
        reminder = [["stays", True]] if stays else []
        self.assertEqual(notices, [{
            "kind": "power_grace", "status": "attention", "title": title, "line": line, "origin": origin,
            "chip": None, "chip_tone": None, "actions": actions, "locale": "en", "key": None, "click": click,
            "stays": stays,
            "content": [["body", origin], ["button", actions[0][0]], ["extra", [line]], ["launch", click],
                        ["more", actions[1:]], *reminder, ["title", title], ["uri", actions[0][1]]],
        }])

    def test_watcher_notices(self):
        cases = watcher_cases()
        # Keep the persistent reminder's XML under the same comparison as an ordinary toast.
        cases.append(dict(next(case for case in cases if case["event"] == "power_grace"
                               and "notices_stay" in case["settings"]), attached=False))
        system_root = self.profile("SystemRoot")
        homes = self.profile("homes")
        spec = self.profile("spec") / "spec.json"
        spec.write_text(json.dumps({"system_root": str(system_root), "cases": [
            dict(case, home=str(homes / ("py-%d" % number) / "home"), codex=str(homes / ("py-%d" % number) / "codex"))
            for number, case in enumerate(cases)]}), encoding="utf-8")
        made = reference.run(WATCHER, str(spec), profile=self.profile("reference"))
        self.assertEqual(made.returncode, 0, made.stderr[-4000:].decode("utf-8", "replace"))
        expected = json.loads(made.stdout.decode("utf-8"))
        # H14: the detached reference supplies the entire localised toast, including the clock.
        plain_toast = next(answer["runs"] for case, answer in zip(cases, expected)
                           if case["event"] == "power_grace" and case["lang"] == "en"
                           and case["via"] == "show" and not case["attached"])
        self.assertEqual(len(plain_toast), 1)
        logs = self.profile("logs")
        pipes = {}
        try:
            for number, case in enumerate(cases):
                language = case["lang"]
                if language not in pipes:
                    pipes[language] = _Pipe(self.environment(language, system_root))
                pipe = pipes[language]
                session = number + 1
                home = homes / ("rs-%d" % number) / "home"
                if case.get("settings"):
                    write_settings(home, case["settings"])
                (home.parent / "codex").mkdir(parents=True, exist_ok=True)
                made_app = pipe.request("app.new", session=session, home=str(home), project_root=str(core.ROOT),
                                        codex_home=str(home.parent / "codex"), managed={},
                                        log_file=str(logs / ("app-%d.log" % number)))
                self.assertNotIn("raised", made_app, made_app)
                if case.get("attached"):
                    pipe.request("app.inbox", session=session, op="attach")
                answer = pipe.request("app.watcher_notice", session=session, event=case["event"],
                                      detail=case["detail"], final=case.get("final", False), via=case["via"],
                                      wait=case.get("wait", 0), presence=case["presence"], powershell=True,
                                      times=[])
                taken = pipe.request("app.inbox", session=session, op="take")
                pipe.request("app.close", session=session)
                mine = {"shown": answer.get("shown"), "raised": answer.get("failed"), "runs": answer.get("runs", []),
                        "notices": [notice_value(each) for each in taken.get("notices", [])]}
                wanted = expected[number]
                if case["event"] == "power_grace" and case.get("attached") and not case["final"]:
                    if case["presence"] != ALLOWED or wanted["notices"]:
                        # Only the route and success can change. Every toast must match the
                        # detached reference down to the script, action, XML and timeout.
                        grace_toast = expected[-1]["runs"] if "notices_stay" in case["settings"] else plain_toast
                        self.assertEqual(len(grace_toast), 1)

                        if wanted["notices"]:
                            self.check_grace_card(wanted["notices"], grace_toast)

                        def route(result):
                            if result["runs"]:
                                self.assertEqual(timed(result)["runs"], timed({"runs": grace_toast})["runs"])
                            return [result["shown"], len(result["notices"]), len(result["runs"])]

                        intended.held(self, "grace %d" % number, route(wanted), route(mine))
                        wanted = dict(wanted, notices=[], runs=grace_toast if case["presence"] == ALLOWED else [],
                                      shown=case["presence"] == ALLOWED)
                if case["event"] == "power_now":
                    # Where a click on the last power notice leads. That address is judged on its own, and all
                    # the rest of the notice as ever.
                    said, now = (sorted(set(re.findall(r"codex-auto-resume:open\?page=\w+", json.dumps(each))))
                                 for each in (wanted, mine))
                    if said != now:
                        intended.held(self, "power_now address", said, now)
                        self.assertEqual((len(said), len(now)), (1, 1))
                        wanted = json.loads(json.dumps(wanted).replace(said[0], now[0]))
                self.compare(number, case, mine, wanted)
        finally:
            for pipe in pipes.values():
                pipe.close()
        self.settle(len(cases))
        shown = {each["shown"] for each in expected}
        self.assertLessEqual({True, False}, shown, shown)
        self.assertTrue(any(each["runs"] for each in expected) and any(each["notices"] for each in expected))
        self.assertTrue(any(each["notices"] and each["notices"][0].get("stays") for each in expected), "none stays")
        diffs.RECORD.append("WatcherNoticeDiff: %d notices, equal" % len(cases))


# ------------------------------------------------------------------------------------------- group 3: car-machine

IDS_EDGES = r'''
from codex_auto_resume.domain import ids
nan, inf = float("nan"), float("inf")
cases = []
# json.dumps(..., allow_nan=False) refusing a NaN or an infinity anywhere in the identity: ValueError (car-machine
# ids.rs `json_error`), whichever member holds it, with and without a home key.
for bad in (nan, inf, -inf, [nan], {"k": inf}, [[1, [-inf]]]):
    for home in ("", "ab" * 32):
        cases.append(["ids.interruption_id", bad, "u", 1.5, 0, home])
        cases.append(["ids.interruption_id", "t", bad, 1.5, 0, home])
        cases.append(["ids.interruption_id", "t", "u", 1.5, bad, home])
    cases.append(["ids.interruption_id", "t", "u", 1.5, 0, bad])
    cases.append(["ids.stalled_id", bad, "u", ""])
    cases.append(["ids.stalled_id", "t", bad, "ab" * 32])
ops = {"ids.interruption_id": ids.interruption_id, "ids.stalled_id": ids.stalled_id}
finish(cases, ops)
'''


class IdsEdgesDiff(Leaves):
    def test_an_identity_json_refuses(self):
        done = self.family(IDS_EDGES, label="covstd-ids", expect_ops=40)
        errors = {each.get("error") for each in done["results"]}
        self.assertIn("ValueError", errors, errors)
        diffs.RECORD.append("IdsEdgesDiff: %d identities json refuses or takes, equal" % len(done["cases"]))
