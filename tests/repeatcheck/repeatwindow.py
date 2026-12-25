"""The fast check's second stage: the Dashboard, offscreen (tests/repeatcheck/RepeatWindow.cs; repeatcheck.py is the rest).

The settings window's own sources (src/gui/window.sources, and the advanced edition's with them) compiled with the check's, the
window built as the pictures' render mode builds it - on no screen, never a window of Windows' desktop - and answered from
what the pinned scratch installation answers (scripts/build/motion_window.py, scripts/build/advanced_shots.py), so nothing is read from an
installation and no process is started.

    python tests/repeatcheck/repeatwindow.py [--action unchanged ...] [--times 24] [--page overview] [--advanced] [--json]

A refresh's bytes by step ("bytes a refresh") and by part ("applied, part by part") are in the JSON of `unchanged` and
`changed`: what it hands out, not what it keeps. Garbage is what a Dashboard left open climbs with between two rare
collections, so the steps of a refresh that says nothing new are judged (HANDED_OUT).
"""
from __future__ import annotations

import argparse
from collections import Counter
import copy
import json
from pathlib import Path
from statistics import median_low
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
    "shown": (2, 1, ("tip", "tip gone", "menu", "menu gone", "list", "list gone", "confetti", "caption tip", "scene beat", "taskbar mark",
                     "conversation message", "once words", "logs", "detection check", "repair", "compatibility refreshed", "started",
                     "settings watched")),
    "mixed": (6, 6, tuple("page " + page for page in PAGES) + ("changed", "failed", "late", "preview", "logs")),
}
# The advanced edition's alone, and what its bridge says to what the waits ask: that the thing waited for is there.
# N=12 gives 24 differences for the two native checks below.
EDITION = {"waits": (12, 1, ("account wait", "accounts wait", "report wait", "hourly wait", "chat wait"))}
EDITION_SAYS = {"advanced-account": {"done": True, "switch": None}, "advanced-accounts": {"done": True, "accounts": []},
                "advanced-report-job": {"done": True, "status": "lost"}, "advanced-ceiling": {"done": True},
                "advanced-chat-read": {"done": True, "turns": [], "messages": []}}
HARNESS = ("RepeatCheck.cs", "RepeatWindow.cs", "RepeatWidgets.cs", "RepeatDesktop.cs")
# Growth known to be there, and why; judged as repeatcheck.KNOWN is.
KNOWN = {
    "opened": {"path": ("windows kept after Dispose", "NavButton.widths"), "numbers": ("managed", "gdi", "handles", "heap", "heaps"),
               "fix": "v0.6.28 decides",
               "why": "a closed Dashboard stays alive after Dispose (1.6 MB and 2 GDI objects a window), held by nothing the walk "
                      "follows (no static of ours, no message filter, idle handler or SystemEvents listener), and NavButton's "
                      "widths are remembered by the Font object, which each window makes anew; harmless where a closed window "
                      "ends its process, which a person's always does (a language or theme change opens a new process)"},
}
# Caches that let everything go at a size of their own: a rise below it is them filling, not growth.
BOUNDED = {"Soft.wrapped": 4097, "Soft.measured": 4097, "WrapLabel.remembered": 8192}

# The most one refresh that says nothing new may hand out, by step: twice what it was measured at on 2026-12-20 for the reading of
# the reply (2,216 bytes of it where nothing changed, 283,064 before that was mended), and a third over it for the whole.
HANDED_OUT = {"reply parsed": 60000, "snapshot applied and laid out": 450000}
# The advanced edition's snapshot carries its page's data too: 455,163 bytes a refresh measured for it on 2026-12-21 (the seat
# fastfull's run of test_repeat_advanced), and a third over it, by the same rule.
HANDED_OUT_ADVANCED = {**HANDED_OUT, "snapshot applied and laid out": 610000}


def sources(advanced: bool) -> list[Path]:
    import guiscan
    found = list(guiscan.sources())
    if advanced:
        lines = (ROOT / "src" / "advanced" / "gui" / "window.sources").read_text(encoding="utf-8").splitlines()
        found += [ROOT / line.strip() for line in lines if line.strip() and not line.strip().startswith(("#", "["))]
    return found


# Leaks put together into one scratch copy of the window's sources, each met by its own action, which must name it: the file,
# the text there once, what takes its place, the path that says it. A snapshot applied listens to the window's clock and is
# held by it; a hint and a question listen to what outlives them.
PLANTS = {
    "unchanged": ("src/gui/DashboardData.cs", "            snapshot = reply;\n",
                  "            snapshot = reply;\n            clock.Tick += delegate { GC.KeepAlive(reply); };\n", "action.Form.clock.{tick}"),
    "widgets": ("src/gui/SoftEggs.cs", "            timer.Tick += delegate { Beat(); };\n",
                "            timer.Tick += delegate { Beat(); };\n            Application.Idle += delegate { GC.KeepAlive(pill); };\n",
                "Application.idleHandler"),
    "questions": ("src/gui/DashboardActions.cs", "            acknowledging = true;\n",
                  "            acknowledging = true;\n            Disposed += delegate { GC.KeepAlive(this); };\n", "action.Form.{events}"),
}
# A frame of the confetti keeps the picture of the one before it.
PLANTS["shown"] = ("src/gui/SoftEggs.cs", "                LayerBits.Release(oldMemory, oldDib, oldPrevious);\n",
                   "                if (oldMemory == IntPtr.Zero) LayerBits.Release(oldMemory, oldDib, oldPrevious);\n", "gdi grew by")
# The mixture meets every one of them but the widgets'.
PLANTS["mixed"] = PLANTS["questions"]
# The window's own past causes put back, in a copy of their own: a closed View logs held through the tables of column widths, a
# closed Dashboard held by the application's idle handlers (5db7b0e18), an answer that says nothing new read whole (e92272345).
PAST = {
    "questions": ("src/gui/Dashboard.cs", "                columnWeights.Remove(list);\n", "", "action.Form.columnWeights"),
    "closed": ("src/gui/SettingsApp.cs", "            Disposed += delegate { StopIdleTurns(); };\n", "", ""),
    "unchanged": ("src/gui/Dashboard.cs", '            if (command != "dashboard") return (Dictionary<string, object>)Json.Parse(line);',
                  "            if (command != null) return (Dictionary<string, object>)Json.Parse(line);", "reply parsed handed out "),
}


def planted(folder: Path, past: bool = False) -> list[Path]:
    copies = {}
    folder = folder / ("past" if past else "planted")
    folder.mkdir(exist_ok=True)
    for name, there, then, _path in (PAST if past else dict(PLANTS, mixed=PLANTS["unchanged"])).values():
        text = copies.get(name) or (ROOT / name).read_text(encoding="utf-8")
        if then and then in text:
            continue
        if text.count(there) != 1:
            raise CheckError("the plant's place is there %d times in %s" % (text.count(there), name))
        copies[name] = text.replace(there, then)
    for name, text in copies.items():
        (folder / Path(name).name).write_text(text, encoding="utf-8")
    return [folder / path.name if path.relative_to(ROOT).as_posix() in copies else path for path in sources(False)]


def build(folder: Path, advanced: bool = False, plant: bool = False, past: bool = False) -> Path:
    exe = folder / ("RepeatAdvanced.exe" if advanced else "RepeatPast.exe" if past else "RepeatPlanted.exe" if plant else "RepeatWindow.exe")
    repeatcheck.ended([str(repeatcheck.test_host_shell.CSC), "-nologo", "-utf8output", "-target:exe", "-platform:x64", "-optimize+",
                       "-reference:System.dll", "-reference:System.Core.dll", "-reference:System.Drawing.dll",
                       "-reference:System.Windows.Forms.dll", "-win32manifest:" + str(ROOT / "src" / "gui" / "app.manifest"),
                       "-main:CodexAutoResume.RepeatCheck", "-out:" + str(exe)]
                      + [str(path) for path in (planted(folder, past) if plant or past else sources(advanced))] + [str(HERE / name) for name in HARNESS]
                      + ([str(ROOT / "src" / "advanced" / "tests" / "RepeatAdvanced.cs")] if advanced else []), 120)
    return exe


def line_of(reply: dict) -> str:
    """One line of the bridge's, as `bridge serve` writes it."""
    return json.dumps({"id": 1, "reply": reply}, ensure_ascii=False, separators=(",", ":"))


def form(answers: list, theme: str, design: str, advanced: bool = False) -> dict:
    lines = [{"key": command, "line": line_of({"ok": True, "result": result})} for command, result in EDITION_SAYS.items()] if advanced else []
    for one in answers:
        # The first reply to a command answers it whatever its argument, as the render mode's does.
        if one["command"] not in [each["key"] for each in lines]:
            lines.append({"key": one["command"], "line": line_of(one["reply"])})
        if one["argument"] is not None:
            lines.append({"key": one["command"] + " " + one["argument"], "line": line_of(one["reply"])})
    # What `questions` asks that no picture does: the plain yes of an action.
    for command in ("failure-seen", "home-suggestion", "start-watcher", "compat-refresh", "detection-check", "logs"):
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
    sys.path.insert(0, str(ROOT / "src" / "advanced" / "src"))
    import advanced_shots
    found = advanced_shots.form_answers(advanced_shots.read_answers("advanced", "near_limit", locale)[0])["answers"]
    # The chat is on, so that its page has a conversation to show and to read again.
    chats = [item for one in found for item in ((one["reply"].get("result") or {}).get("capabilities") or ()) if item.get("id") == "codex_chat"]
    if not chats:
        raise repeatcheck.CheckError("the advanced list here has no codex_chat")
    for item in chats:
        item["state"] = "armed"
    return found


def given(folder: Path, page: str = "overview", advanced: bool = False) -> Path:
    import make_screenshots
    first, second = answers("en", advanced), answers("ko", advanced)
    dashboard = next(one["reply"] for one in first if one["command"] == "dashboard")
    path = folder / ("advanced.json" if advanced else "window.json")
    path.write_text(json.dumps({"now": float(make_screenshots.ENVELOPE_NOW), "page": page,
                                "forms": [form(first, "light", "soft", advanced), form(second, "dark", "classic", advanced)],
                                "dashboards": [line_of(one) for one in changed(dashboard)]}, ensure_ascii=False), encoding="utf-8")
    return path


NATIVE = ("heap", "heaps")
# Judged by the whole stretch, and by two more where it rose, not by the single steps (SampleHeaps in the C#): `opened`, whose
# two numbers are known growth, and `shown`, whose four steps are too few for Windows' own movement in it (repeatcheck.HELD;
# steps of 5 to 49 KB a repetition with nothing kept, 2026-12-22).
WHOLE = ("opened", "shown")


def sampled(action: str) -> tuple:
    return () if action in WHOLE else NATIVE


# All contiguous windows of allocated bytes in the three 192-reading recordings (2026-12-22).
# Inject k bytes every 1st, 2nd or 3rd repetition, trying every phase. For each frequency the pair is the
# smallest integer k caught everywhere / the first k from which every larger k is caught too (4 KiB allowance).
# Exact cancellations can hide an isolated larger k. Clean maxima are in bytes per step and bytes in total.
# steps   windows   max low median   max kept   every step   every 2nd    every 3rd
#    12       540                0       3144    1366/1573   7241/11333   81153/93433
#    24       504                0       3144      171/171    2049/3145    9077/10377
def unmatched(steps: list) -> list:
    """Pair equal steps up and down one for one, in either order. An unrelated release cannot offset a leak."""
    up = Counter(step for step in steps if step > 0)
    down = Counter(-step for step in steps if step < 0)
    return sorted((up - down).elements())


def native_growth(found: dict) -> list[str]:
    """Steady growth and intermittent growth, both against the allowance for the entire stretch."""
    reps = 2 * int(found["times"])
    # Each reply keeps different rows. Compare the state after each complete cycle of the three replies.
    stride = 3 if found["action"] == "changed" else 1
    slopes = found["native slopes"] = {}
    kept = found["native kept"] = {}
    wrong = []
    for name in sampled(found["action"]):
        steps = found.get("native", {}).get(name, [])
        if len(steps) != reps:
            raise CheckError("expected %d differences for %s, got %d; rebuild the window check" % (reps, name, len(steps)))
        if stride > 1:
            steps = [sum(steps[i:i + stride]) for i in range(0, reps, stride)]
        count = len(steps)
        most = repeatcheck.allowance(found, name)
        middle = median_low(steps)
        slopes[name] = middle / stride
        if count >= 12:
            drop = (count + 4) // 5
            kept[name] = sum(unmatched(steps)[:-drop])
        if middle * count > most:
            wrong.append("%s grew by %g bytes a repetition (low median of %d steps; allowance %d over %d)" %
                         (name, slopes[name], count, most, reps))
        elif name in kept and kept[name] > most:
            wrong.append(f"{name} kept {kept[name]:,} bytes over {count} steps that no step gave back "
                         f"(the {drop} largest left out; allowance {most})")
    return wrong


def judge(found: dict) -> list[str]:
    native = native_growth(found)
    found.setdefault("once", [])
    found = dict(found)
    kept = found.get("windows kept")
    if kept:
        found["rising"] = found["rising"] + [{"path": "windows kept after Dispose", "n": kept[0], "2n": kept[1], "4n": kept[2]}]
    wrong = []
    if found["action"] == "unchanged":
        wrong = ["%s handed out %d bytes a refresh (at most %d)" % (step, found["bytes a refresh"][step], most)
                 for step, most in (HANDED_OUT_ADVANCED if found.get("edition") == "advanced" else HANDED_OUT).items()
                 if found.get("bytes a refresh", {}).get(step, 0) > most]
    musts = {**ACTIONS, **EDITION}[found["action"]][2] + (("page advanced",) if found.get("edition") == "advanced" and found["action"] == "pages" else ())
    return wrong + native + repeatcheck.judge(found, KNOWN, musts, BOUNDED, sampled=sampled(found["action"]))


def run(exe: Path, task: Path, action: str, times: int | None = None, seconds: float = 1800) -> dict:
    asked = {**ACTIONS, **EDITION}[action]
    times = asked[0] if times is None else times
    if times < 1 or times % asked[1]:
        raise CheckError("N is a whole number of turns of %d: %d is not" % (asked[1], times))
    found = json.loads(repeatcheck.ended([str(exe), str(task), action, str(times)], seconds,
                                         repeatcheck.asked_again(action, times, KNOWN, BOUNDED, sampled=sampled(action))).stdout)
    found["edition"] = "advanced" if exe.stem == "RepeatAdvanced" else "standard"
    return found


def settled(exe: Path, task: Path, action: str, times: int | None = None) -> tuple[dict, list[str]]:
    """One run, one verdict. Only the other counters and the walk can ask for two more stretches."""
    found = run(exe, task, action, times)
    return found, judge(found)


def main(arguments=None) -> int:
    parser = argparse.ArgumentParser(description="Repeat the Dashboard's actions offscreen and name what grows.")
    parser.add_argument("--action", action="append", choices=sorted({**ACTIONS, **EDITION}))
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
            found, wrong = settled(exe, task, action, options.times)
            every.append(found)
            found["wrong"] = wrong
            if not options.json:
                print(repeatcheck.line(found))
                for wrong in found["wrong"]:
                    print("    " + wrong)
        if options.json:
            print(json.dumps(every, ensure_ascii=False, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
