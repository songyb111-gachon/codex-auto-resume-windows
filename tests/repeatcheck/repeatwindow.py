"""The fast check's second stage: the Dashboard, offscreen (tests/repeatcheck/RepeatWindow.cs; repeatcheck.py is the rest).

The settings window's own sources (gui/window.sources, and the advanced edition's with them) compiled with the check's, the
window built as the pictures' render mode builds it - on no screen, never a window of Windows' desktop - and answered from
what the pinned scratch installation answers (build/motion_window.py, build/advanced_shots.py), so nothing is read from an
installation and no process is started.

    python tests/repeatcheck/repeatwindow.py [--action unchanged ...] [--times 24] [--page overview] [--advanced] [--json]

A refresh's bytes by step ("bytes a refresh") and by part ("applied, part by part") are in the JSON of `unchanged` and
`changed`: what it hands out, not what it keeps, so nothing judges them.
"""
from __future__ import annotations

import argparse
import copy
import json
from pathlib import Path
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import repeatcheck  # noqa: E402
from repeatcheck import HERE, ROOT, CheckError  # noqa: E402

PAGES = ("overview", "pending", "history", "statistics", "diagnostics", "settings")
# Each action: N, the turn it is a whole number of, and what it must be seen to do.
ACTIONS = {
    "unchanged": (12, 6, ("refresh",)),
    "changed": (12, 6, ("refresh",)),
    "failed": (6, 6, ("refresh", "failed")),
    "late": (6, 6, ("refresh", "late")),
    "pages": (4, 1, tuple("page " + page for page in PAGES)),
    "opened": (2, 2, ("opened",)),
    "widgets": (3, 1, ("Transition", "AsideLabel", "AsideLabel aside", "HaloDot", "SoftDayScene", "PillHint", "BusyHold", "SkeletonWait",
                       "Skeleton", "SoftPage", "SoftScrollBar", "SoftReveal")),
    "questions": (4, 1, ("failure seen", "failure read", "called", "preview", "power off seen", "conversation message", "once words",
                         "logs", "detection check")),
    "mixed": (6, 6, tuple("page " + page for page in PAGES) + ("changed", "failed", "late", "preview", "logs")),
}
HARNESS = ("RepeatCheck.cs", "RepeatWindow.cs", "RepeatWidgets.cs")
# Growth known to be there, and why; judged as repeatcheck.KNOWN is.
LOGS_KEPT = {"path": ("action.Form.wholeColumns", "action.Form.columnWeights"), "numbers": ("managed", "heap", "heaps"), "fix": "v0.6.28",
             "why": "a closed Logs dialog's list stays in two tables of the window (gui/Dashboard.cs FitColumns' columnWeights, "
                    "gui/DashboardTools.cs wholeColumns), 8 KB a dialog, until the window closes"}
KNOWN = {
    "opened": {"path": ("windows kept after Dispose", "NavButton.widths"), "numbers": ("managed", "gdi", "handles", "heap", "heaps"),
               "fix": "v0.6.28 decides",
               "why": "a closed Dashboard stays alive after Dispose (1.6 MB and 2 GDI objects a window), held by nothing the walk "
                      "follows (no static of ours, no message filter, idle handler or SystemEvents listener), and NavButton's "
                      "widths are remembered by the Font object, which each window makes anew; harmless where a closed window "
                      "ends its process, which a person's always does (a language or theme change opens a new process)"},
    "questions": LOGS_KEPT,
    "mixed": LOGS_KEPT,
}
# Caches that let everything go at a size of their own: a rise below it is them filling, not growth.
BOUNDED = {"Soft.wrapped": 4097, "Soft.measured": 4097, "WrapLabel.remembered": 8192}


def sources(advanced: bool) -> list[Path]:
    import guiscan
    found = list(guiscan.sources())
    if advanced:
        lines = (ROOT / "advanced" / "gui" / "window.sources").read_text(encoding="utf-8").splitlines()
        found += [ROOT / line.strip() for line in lines if line.strip() and not line.strip().startswith(("#", "["))]
    return found


# Leaks put together into one scratch copy of the window's sources, each met by its own action, which must name it: the file,
# the text there once, what takes its place, the path that says it. A snapshot applied listens to the window's clock and is
# held by it; a hint and a question listen to what outlives them.
PLANTS = {
    "unchanged": ("gui/DashboardData.cs", "            snapshot = reply;\n",
                  "            snapshot = reply;\n            clock.Tick += delegate { GC.KeepAlive(reply); };\n", "action.Form.clock.{tick}"),
    "widgets": ("gui/SoftEggs.cs", "            timer.Tick += delegate { Beat(); };\n",
                "            timer.Tick += delegate { Beat(); };\n            Application.Idle += delegate { GC.KeepAlive(pill); };\n",
                "Application.idleHandler"),
    "questions": ("gui/DashboardActions.cs", "            acknowledging = true;\n",
                  "            acknowledging = true;\n            Disposed += delegate { GC.KeepAlive(this); };\n", "action.Form.{events}"),
}
# The mixture meets every one of them but the widgets'.
PLANTS["mixed"] = PLANTS["questions"]


def planted(folder: Path) -> list[Path]:
    copies = {}
    for name, there, then, _path in dict(PLANTS, mixed=PLANTS["unchanged"]).values():
        text = copies.get(name) or (ROOT / name).read_text(encoding="utf-8")
        if then in text:
            continue
        if text.count(there) != 1:
            raise CheckError("the plant's place is there %d times in %s" % (text.count(there), name))
        copies[name] = text.replace(there, then)
    for name, text in copies.items():
        (folder / Path(name).name).write_text(text, encoding="utf-8")
    return [folder / path.name if path.relative_to(ROOT).as_posix() in copies else path for path in sources(False)]


def build(folder: Path, advanced: bool = False, plant: bool = False) -> Path:
    exe = folder / ("RepeatAdvanced.exe" if advanced else "RepeatPlanted.exe" if plant else "RepeatWindow.exe")
    repeatcheck.ended([str(repeatcheck.test_host_shell.CSC), "-nologo", "-utf8output", "-target:exe", "-platform:x64", "-optimize+",
                       "-reference:System.dll", "-reference:System.Core.dll", "-reference:System.Drawing.dll",
                       "-reference:System.Windows.Forms.dll", "-win32manifest:" + str(ROOT / "gui" / "app.manifest"),
                       "-main:CodexAutoResume.RepeatCheck", "-out:" + str(exe)]
                      + [str(path) for path in (planted(folder) if plant else sources(advanced))] + [str(HERE / name) for name in HARNESS]
                      + ([str(ROOT / "advanced" / "tests" / "RepeatAdvanced.cs")] if advanced else []), 120)
    return exe


def line_of(reply: dict) -> str:
    """One line of the bridge's, as `bridge serve` writes it."""
    return json.dumps({"id": 1, "reply": reply}, ensure_ascii=False, separators=(",", ":"))


def form(answers: list, theme: str, design: str) -> dict:
    lines = []
    for one in answers:
        # The first reply to a command answers it whatever its argument, as the render mode's does.
        if one["command"] not in [each["key"] for each in lines]:
            lines.append({"key": one["command"], "line": line_of(one["reply"])})
        if one["argument"] is not None:
            lines.append({"key": one["command"] + " " + one["argument"], "line": line_of(one["reply"])})
    # What `questions` asks that no picture does: the plain yes of an action.
    for command in ("failure-seen", "home-suggestion"):
        if command not in [each["key"] for each in lines]:
            lines.append({"key": command, "line": line_of({"ok": True})})
    return {"theme": theme, "design": design, "answers": lines}


def changed(reply: dict) -> list[dict]:
    """Three Dashboards after one another: as it is, with the first recovery gone to History, and with none waiting."""
    moved, none = copy.deepcopy(reply), copy.deepcopy(reply)
    if moved.get("pending"):
        row = dict(moved["pending"].pop(0))
        row["interruption_id"] = "moved-" + str(row.get("interruption_id"))
        moved["history"] = [row] + (moved.get("history") or [])
    none["pending"] = []
    return [reply, moved, none]


def answers(locale: str, advanced: bool) -> list:
    import motion_window
    if not advanced:
        return motion_window.answers(locale)
    sys.path.insert(0, str(ROOT / "advanced" / "src"))
    import advanced_shots
    return advanced_shots.form_answers(advanced_shots.read_answers("advanced", "near_limit", locale)[0])["answers"]


def given(folder: Path, page: str = "overview", advanced: bool = False) -> Path:
    import make_screenshots
    first, second = answers("en", advanced), answers("ko", advanced)
    dashboard = next(one["reply"] for one in first if one["command"] == "dashboard")
    path = folder / ("advanced.json" if advanced else "window.json")
    path.write_text(json.dumps({"now": float(make_screenshots.ENVELOPE_NOW), "page": page,
                                "forms": [form(first, "light", "soft"), form(second, "dark", "classic")],
                                "dashboards": [line_of(one) for one in changed(dashboard)]}, ensure_ascii=False), encoding="utf-8")
    return path


def judge(found: dict) -> list[str]:
    """repeatcheck.judge, with the native heap's blocks told from growth: the window's heap takes one block of 10 KiB or so at
    some moment of a run, where what a repetition keeps is there from N to 2N too, half of what it is from 2N to 4N. A
    keeper that only starts after 2N repetitions is therefore not seen in the two heap numbers (the others see it)."""
    found = dict(found)
    growth = dict(found["growth"])
    for name in ("heap", "heaps"):
        first, then = growth[name]
        if first * 4 < then:
            growth[name] = [first, 0]
    found["growth"] = growth
    kept = found.get("windows kept")
    if kept:
        found["rising"] = found["rising"] + [{"path": "windows kept after Dispose", "n": kept[0], "2n": kept[1], "4n": kept[2]}]
    musts = ACTIONS[found["action"]][2] + (("page advanced",) if found.get("edition") == "advanced" and found["action"] == "pages" else ())
    return repeatcheck.judge(found, KNOWN, musts, BOUNDED)


def run(exe: Path, task: Path, action: str, times: int | None = None, seconds: float = 900) -> dict:
    times = ACTIONS[action][0] if times is None else times
    if times < 1 or times % ACTIONS[action][1]:
        raise CheckError("N is a whole number of turns of %d: %d is not" % (ACTIONS[action][1], times))
    found = json.loads(repeatcheck.ended([str(exe), str(task), action, str(times)], seconds).stdout)
    found["edition"] = "advanced" if exe.stem == "RepeatAdvanced" else "standard"
    return found


def main(arguments=None) -> int:
    parser = argparse.ArgumentParser(description="Repeat the Dashboard's actions offscreen and name what grows.")
    parser.add_argument("--action", action="append", choices=sorted(ACTIONS))
    parser.add_argument("--times", type=int)
    parser.add_argument("--page", choices=PAGES + ("advanced",), default="overview", help="the page the refresh actions stand on")
    parser.add_argument("--advanced", action="store_true", help="the advanced edition's window")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--keep", type=Path, help="a folder for the build and the replies, used again where they are there")
    options = parser.parse_args(arguments)
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    repeatcheck.lowered()
    with tempfile.TemporaryDirectory(prefix="car-repeat-") as scratch:
        folder = options.keep or Path(scratch)
        folder.mkdir(exist_ok=True)
        started = time.monotonic()
        exe = folder / ("RepeatAdvanced.exe" if options.advanced else "RepeatWindow.exe")
        task = folder / ("advanced.json" if options.advanced else "window.json")
        exe = exe if exe.is_file() else build(folder, options.advanced)
        print("built in %.1f s" % (time.monotonic() - started), file=sys.stderr)
        task = task if task.is_file() else given(folder, options.page, options.advanced)
        print("ready in %.1f s" % (time.monotonic() - started), file=sys.stderr)
        every = []
        for action in options.action or ():
            found = run(exe, task, action, options.times)
            every.append(found)
            found["wrong"] = judge(found)
            if not options.json:
                print(repeatcheck.line(found))
                for wrong in found["wrong"]:
                    print("    " + wrong)
        if options.json:
            print(json.dumps(every, ensure_ascii=False, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
