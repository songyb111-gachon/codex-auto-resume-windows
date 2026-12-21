"""The fast check (v0.6.28): every action of the host's surfaces repeated, what the process holds read, the grower named.

A 24-hour run finds growth late and cannot say what grew. This repeats each action N, 2N and 4N times in seconds, over the
host's own sources (gui/host.sources) compiled with an entry of their own (RepeatCheck.cs, RepeatActions.cs), and judges

* what is HELD after a full collection, from 2N to 4N: managed bytes, GDI and USER objects, kernel handles, GDI+ objects,
  and the bytes the heaps' blocks hold (HeapSummary's allocated, not committed). Each number's quantum is what it moved over
  an empty loop of the same shape in the same process, or QUANTUM's floor where that is more. Private memory is printed,
  never judged: it moves by whole segments;
* every collection, array, chain or event whose count rose from 2N to 4N, by its path, found by walking the object graph
  (RepeatGraph): nobody lists what may grow. A walk cut short by its limits is a failure, never a pass;
* where either of those rose, two stretches more of 2N each in the same process: what grows goes on, and a step Windows or the
  runtime makes once, late, does not (`lasting`; CI run 50660388882 met one, 11,104 bytes over 6 repetitions);
* that the action did its work: nothing in the surfaces' log (they log their own errors and go on), the calls it must make made;
* for an action that changes nothing (`look`), the bytes handed out too: garbage nobody keeps, made four times a second, is
  what the host's private memory climbed with between two rare collections (tests/test_host_memory.py). What is held
  cannot see it.

It is a filter before a pre-release, not the judge: a leak smaller than a quantum over 2N repetitions that is in no
collection passes, and so does one in an action not here (tests/data/repeat_coverage.json says which those are). Nothing is
shown: no window on screen, no notification-area icon, no registry write, no network.

    python tests/repeatcheck/repeatcheck.py [--action popup ...] [--times 24] [--json] [--plant NAME]
    python tests/repeatcheck/repeatcheck.py --coverage
"""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
for _folder in (ROOT / "tests", ROOT / "build", ROOT / "src"):
    if str(_folder) not in sys.path:
        sys.path.insert(0, str(_folder))

import test_host_shell  # noqa: E402

HARNESS = ("RepeatCheck.cs", "RepeatActions.cs")
# Beside a person's work and, on the maintainer's PC, beside a measurement: never in front of either.
# One process of ours at a time, the runner itself included: see lowered().
FLAGS = getattr(subprocess, "CREATE_NO_WINDOW", 0) | getattr(subprocess, "BELOW_NORMAL_PRIORITY_CLASS", 0)

# Each action: N for the test, and the calls it must be seen to make. N is a whole number of turns of the variants and the
# snapshots (TURN), so each of the three readings is taken on the same variant with every look met at least once.
TURN = 6
ACTIONS = {
    "frames": (6, ("frame",)),
    "icon": (24, ("Shell_NotifyIconW", "CreateIconIndirect", "DestroyIcon", "popup opened")
                 + tuple("menu entry %d" % entry for entry in range(7))),
    "tip": (24, ("UpdateLayeredWindow", "ShowWindow", "NotifyWinEvent")),
    "popup": (6, ("update", "ShowWindow", "pressed", "row menu", "first read waited for", "SetWindowPos")),
    "menu": (12, ("UpdateLayeredWindow", "submenu", "chosen")),
    "card": (6, ("card", "breath")),
    "stack": (6, ("card", "UpdateLayeredWindow", "focus line", "waited")),
    "look": (3000, ()),
    "refused": (12, ("refused",)),
    "asked": (48, ("answered",)),
    # All of them in one process, in an order CAR_REPEAT_SEED replays (the answer's "seed").
    "mixed": (6, ("icon", "tip", "popup", "menu", "card", "stack", "look")),
}
# Growth the product is known to have, each until its fix: the action that meets it, the collection (and what its entries
# hold), the numbers those entries move, why, and the version that fixes it. Exactly this may grow: anything else fails,
# and so does the collection once it no longer grows, so an entry cannot outlive its fix.
# None now: v0.6.28 ended the two there were (a refused card's notice, the object made for a screen reader).
KNOWN = {}
# What Windows holds for a while and gives back by itself: the most a repetition may add on top of the quantum, in bytes.
# `asked`: the process heap rises by about 250 bytes for each popup whose object was handed to a screen reader, and falls back
# in one step now and then: four long runs of 24 popups a round (2026-12-21) rose by 80 to 160 KB between two falls, the longest
# by 230 KB in 65 rounds with no fall before its end. It does so whether or not the object is disconnected, and as much for five
# questions as for one; our object alone, handed to nobody, stays within 75 KB, and the managed memory never moved. So it is
# Windows' side of the handing over. 96 popups moved 33 KB, the steepest 96 of the long runs about 51 KB.
# `shown` (measured 2026-12-21: every busy block of the process heap counted by size, each part of it alone for 160 to 240
# rounds). One size alone rose to the end, 4,172 bytes, by one in 5 to 10 rounds and ever slower: combase.dll's records of its
# talk with Windows' own COM service (RpcSs), held by one table that never grew. Without them the dialogs ended within 6 blocks
# of where they stood at round 110, the settings' actions lower, and the tips, menus and lists went up and down between 3,741
# and 3,775 KB. On the way there the heap climbs and falls by itself: 4 rounds moved it by up to 37 KB where they are judged and by
# up to 88 KB after, and once, on a busy PC, by 101 KB and then by 39 and -1. At N=2 this lets 64 KB pass, and a rise past it is
# measured twice more before it counts; managed memory, GDI, USER, handles and collections are judged to the one.
HELD = {"asked": {"heap": 1024, "heaps": 1024}, "shown": {"heap": 15 << 10, "heaps": 15 << 10}}
JUDGED = ("managed", "gdi", "user", "handles", "gdiplus", "heap", "heaps", "committed")
# The least growth from 2N to 4N that is more than the reading's own movement, in all (not per repetition).
# The bytes: the runtime takes a block of 1.7 KiB now and then, and Windows keeps 56 bytes of every start of GDI+, which the
# last surface to let it go shuts down (`card`, `stack`: 56 a repetition, 0 with GDI+ held through the action).
# Committed (every heap's, part C): pages, which a heap takes and gives back in steps of its own; the most an action that
# keeps nothing moved it here was 638,976 (`opened` at N=2, 2026-12-21), with `shown` 380,928 and `widgets` 110,592.
QUANTUM = {"managed": 4096, "gdi": 0, "user": 0, "handles": 0, "gdiplus": 0, "heap": 4096, "heaps": 4096, "given": 65536, "committed": 1 << 20}

# Leaks planted in a scratch copy of the sources, each behind its own switch (RepeatPlant.On): the action that meets it, the
# file, a text that is there once, and what takes its place. The first four are this host's own past causes put back; the
# rest are one of each kind a surface could keep.
PLANTS = {
    # v0.6.28: the notice of a card that could not be shown, and a window a screen reader had asked about (d9da37c7a).
    "refusal": ("refused", "gui/CardStack.cs", "                Drop(card);\n                notices.Remove(card);\n                return null;",
                "                Drop(card);\n                if (!RepeatPlant.Is(\"refusal\")) notices.Remove(card);\n                return null;"),
    "reader": ("asked", "gui/SurfaceAccess.cs", "                made.Add(surface, found);",
               "                made.Add(surface, found);\n                if (RepeatPlant.Is(\"reader\")) madeBefore[surface] = found;"),
    "names": ("icon", "gui/TrayIcon.cs", "            iconNames.Remove(handle.ToInt64());",
              "            if (!RepeatPlant.Is(\"names\")) iconNames.Remove(handle.ToInt64());"),
    "strings": ("look", "gui/HostPump.cs", "                return new Id\n                {",
                "                if (RepeatPlant.Is(\"strings\")) GC.KeepAlive(information.VolumeSerialNumber + \":\" + information.FileIndexLow);\n"
                "                return new Id\n                {"),
    "list": ("popup", "gui/PopupWindow.cs", "            ReadLook();\n            RequestRead();",
             "            if (RepeatPlant.Is(\"list\")) openings.Add(Keyboard);\n            ReadLook();\n            RequestRead();"),
    "event": ("menu", "gui/MenuWindow.cs", "            OnChoose = onChoose;\n            Owner = owner;",
              "            if (RepeatPlant.Is(\"event\")) Opened += Destroy;\n            OnChoose = onChoose;\n            Owner = owner;"),
    "gdi": ("card", "gui/CardWindow.cs", "                DrawCard();\n                if (windows) CreateWindows();",
            "                if (RepeatPlant.Is(\"gdi\")) SurfaceNative.CreateRoundRectRgn(0, 0, 9, 9, 3, 3);\n"
            "                DrawCard();\n                if (windows) CreateWindows();"),
    "window": ("menu", "gui/MenuWindow.cs", "            Entries = new List<object>(entries);",
               "            if (RepeatPlant.Is(\"window\"))\n"
               "                SurfaceNative.CreateWindowExW(0, \"STATIC\", \"\", 0, 0, 0, 0, 0, new IntPtr(-3), IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);\n"
               "            Entries = new List<object>(entries);"),
    "timer": ("menu", "gui/MenuWindow.cs", "            renderer.Letters = Letters;\n            Selected = null;",
              "            if (RepeatPlant.Is(\"timer\")) SurfaceNative.SetTimer(IntPtr.Zero, UIntPtr.Zero, 0x7FFFFFFF, IntPtr.Zero);\n"
              "            renderer.Letters = Letters;\n            Selected = null;"),
    "handle": ("look", "gui/HostPump.cs", "                CloseHandle(file);",
               "                if (!RepeatPlant.Is(\"handle\")) CloseHandle(file);"),
    "native": ("icon", "gui/TrayIcon.cs", "            string name = \"frame\" + (++iconsMade);",
               "            if (RepeatPlant.Is(\"native\")) Marshal.AllocHGlobal(48);\n            string name = \"frame\" + (++iconsMade);"),
}
# What the planted text needs declared: file, the text it goes after, the declaration.
DECLARED = (
    ("gui/SurfaceAccess.cs", "        private const int RPC_E_CHANGED_MODE = -2147417850;\n",
     "        private static readonly Dictionary<object, AccessObject> madeBefore = new Dictionary<object, AccessObject>();\n"),
    ("gui/PopupWindow.cs", "        internal bool Days;\n", "        private readonly List<object> openings = new List<object>();\n"),
    ("gui/MenuWindow.cs", "        private static int made;\n", "#pragma warning disable 67\n        private static event Action Opened;\n#pragma warning restore 67\n"),
)
PLANT_SOURCE = """namespace CodexAutoResume
{
    internal static class RepeatPlant
    {
        internal static string On = "";
        internal static bool Is(string name) { return On == name; }
    }
}
"""


class CheckError(RuntimeError):
    pass


def lowered() -> None:
    """This process below the others on the PC: the check runs beside a person's work, or a measurement."""
    if sys.platform == "win32":
        import ctypes
        kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        kernel.GetCurrentProcess.restype = ctypes.c_void_p
        kernel.SetPriorityClass.argtypes = (ctypes.c_void_p, ctypes.c_uint32)
        kernel.SetPriorityClass(kernel.GetCurrentProcess(), subprocess.BELOW_NORMAL_PRIORITY_CLASS)


def ended(command: list, seconds: float, told: dict | None = None) -> subprocess.CompletedProcess:
    try:
        done = subprocess.run(command, stdin=subprocess.DEVNULL, capture_output=True, encoding="utf-8", errors="replace", timeout=seconds,
                              creationflags=FLAGS, env=dict(os.environ, **told) if told else None)
    except subprocess.TimeoutExpired as late:
        raise CheckError("not done in %d s: the machine was too busy, or it never ends - nothing was judged" % seconds) from late
    if done.returncode != 0:
        raise CheckError((done.stdout + done.stderr)[-4000:])
    return done


def planted(folder: Path) -> list[Path]:
    """The host's sources copied to `folder` with every leak of PLANTS in them, each behind its own switch."""
    texts = {name: (ROOT / name).read_text(encoding="utf-8") for name in test_host_shell.sources()}
    edits = [(name, old, new) for _action, name, old, new in PLANTS.values()]
    edits += [(name, after, after + added) for name, after, added in DECLARED]
    for name, old, new in edits:
        if texts[name].count(old) != 1:
            raise CheckError("the planted leak's place in %s is there %d times, not once: %r" % (name, texts[name].count(old), old))
        texts[name] = texts[name].replace(old, new)
    paths = []
    for name, text in texts.items():
        path = folder / "planted" / Path(name).name
        path.parent.mkdir(exist_ok=True)
        path.write_text(text, encoding="utf-8")
        paths.append(path)
    plant = folder / "planted" / "RepeatPlant.cs"
    plant.write_text(PLANT_SOURCE, encoding="utf-8")
    return paths + [plant]


def build(folder: Path, plants: bool = False) -> Path:
    """The harness compiled with the host's sources as make_gui.ps1 compiles them, under the host's own manifest (its heap)."""
    exe = folder / ("RepeatPlanted.exe" if plants else "RepeatCheck.exe")
    sources = planted(folder) if plants else [ROOT / name for name in test_host_shell.sources()]
    ended([str(test_host_shell.CSC), "-nologo", "-utf8output", "-target:exe", "-platform:x64", "-optimize+", "-warnaserror",
           "-reference:System.dll", "-reference:System.Core.dll", "-reference:System.Drawing.dll",
           "-win32manifest:" + str(test_host_shell.GUI / "host.manifest"),
           "-main:CodexAutoResume.RepeatCheck", "-out:" + str(exe)]
          + [str(path) for path in sources] + [str(HERE / name) for name in HARNESS], 120)
    return exe


# ---------------------------------------------------------------------------------------------- what the surfaces are given
NOW = 1_800_000_000.0                                  # an ordinary day (2027-01-15)
CHRISTMAS, NEW_YEAR = 1_798_200_000.0, 1_798_804_800.0  # noon-ish of 2026-12-25 and 2027-01-01, UTC
LOOKS = (None, "christmas", "new_year", "birthday", "seollal", "chuseok")


def plain(value):
    """As the core's JSON gives it: objects, lists, and every number a double."""
    if hasattr(value, "items"):
        return {str(key): plain(one) for key, one in value.items()}
    if isinstance(value, (list, tuple)):
        return [plain(one) for one in value]
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return float(value)
    return value if value is None or isinstance(value, bool) else str(value)


def _rows(count: int) -> list:
    return [{"interruption_id": "interruption-%d" % n, "thread_id": "thread-%d" % n, "state": "waiting_reset",
             "category": "usage_limit", "eligible_at": NOW + 600 * (n + 1), "overlays": [], "thread_enabled": True,
             "hold": None, "tier": None} for n in range(count)]


def _popup(strings: dict, count: int) -> dict:
    from codex_auto_resume.ui.popup.model import row_menu, view_model
    status = {"watcher_running": True, "enabled": True, "watcher": {"ticking": True}, "pending": count, "codes": {}}
    view = view_model(_rows(count), status, strings, NOW)
    for task in view["tasks"]:
        task["busy"] = False
    view["toggle_busy"] = False
    return {"view": view, "menus": [[task["interruption_id"], row_menu(task, strings, "automatic")] for task in view["tasks"]],
            "read": True, "attention": False}


def given(folder: Path) -> Path:
    """What the core hands the surfaces, as one JSON file: six variants of language, look, date, size and content."""
    import make_screenshots as shots
    from codex_auto_resume import l10n, notice_card
    looks = (
        {"locale": "en", "theme": "light", "design": "soft", "now": NOW, "day": None, "dpi": 144, "text": 1.0},
        {"locale": "ko", "theme": "dark", "design": "soft", "now": CHRISTMAS, "day": "christmas", "dpi": 96, "text": 1.0},
        {"locale": "ar", "theme": "light", "design": "classic", "now": NOW, "day": None, "dpi": 120, "text": 1.0},
        {"locale": "en", "theme": "dark", "design": "soft", "now": NOW, "day": None, "dpi": 96, "text": 1.0, "contrast": True},
        {"locale": "ja", "theme": "dark", "design": "classic", "now": NOW, "day": None, "dpi": 96, "text": 1.5, "reduced": True},
        {"locale": "ko", "theme": "light", "design": "soft", "now": NEW_YEAR, "day": "new_year", "dpi": 144, "text": 1.0},
    )
    variants = []
    for index, look in enumerate(looks):
        strings = dict(l10n.catalog(look["locale"]))
        variants.append(dict({"contrast": False, "reduced": False, "edition": ("standard", "advanced")[index % 2]}, **look,
                             strings=strings, popup=_popup(strings, (2, 0, 3, 1, 5, 2)[index]),
                             card=notice_card.view(shots.card_notice(look["locale"]))))
    meter = {"windows": [{"window_minutes": 300, "used_percent": 12.5}, {"window_minutes": 10080, "used_percent": 99.6}]}
    snapshots = [{"enabled": True, "waiting": 0, "running": 0, "watcher_running": True},
                 {"enabled": True, "waiting": 2, "running": 1, "next_at": NOW + 200},
                 {"enabled": False, "waiting": 3},
                 {"enabled": True, "waiting": 1, "failures": 1, "failure_unseen": True},
                 {"enabled": True, "failures": 1, "unconfirmed_unseen": True, "unconfirmed": True},
                 {"enabled": True, "waiting": 1, "next_at": NOW + 3725, "advanced": {"meter": meter}}]
    submenu = [{"id": 91, "text": "One", "enabled": True, "checked": True}, None,
               {"id": 92, "text": "Two", "enabled": True, "checked": False}]
    assert len(variants) == len(snapshots) == len(LOOKS) == TURN
    program = folder / "CodexAutoResume.exe"
    program.write_bytes(b"MZ")
    path = folder / "given.json"
    path.write_text(json.dumps({"variants": plain(variants), "snapshots": plain(snapshots), "submenu": plain(submenu),
                                "looks": LOOKS, "program": str(program),
                                "icon": str(ROOT / "assets" / "codex-auto-resume.ico")}, ensure_ascii=False), encoding="utf-8")
    return path


# ---------------------------------------------------------------------------------------------- one action, and its verdict
def run(exe: Path, task: Path, action: str, times: int | None = None, plant: str | None = None, seconds: float = 1800) -> dict:
    times = ACTIONS[action][0] if times is None else times
    if times < TURN or times % TURN:
        raise CheckError("N is a whole number of turns of the %d variants: %d is not" % (TURN, times))
    return json.loads(ended([str(exe), str(task), action, str(times)] + ([plant] if plant else []), seconds, asked_again(action, times)).stdout)


def asked_again(action: str, times: int, table: dict | None = None, bounded: dict | None = None, *, sampled: tuple = ()) -> dict:
    """What the program is told so that it measures two longer stretches where something rose: the most of each number, and what is known."""
    known = (KNOWN if table is None else table).get(action)
    paths = (known["path"],) if known and isinstance(known["path"], str) else (known["path"] if known else ())
    numbers = {name: QUANTUM[name] + 2 * times * HELD.get(action, {}).get(name, 0) for name in JUDGED
               if name not in sampled and not (known and name in known["numbers"])}
    return {"CAR_REPEAT_AGAIN": json.dumps({"numbers": numbers, "paths": dict({path: 1 << 50 for path in paths}, **(bounded or {}))})}


def lasting(grew: float, more: list, most: float) -> bool:
    """Whether what rose by `grew` from 2N to 4N goes on rising in the two stretches after it, as long each (4N to 6N, 6N to 8N).

    A leak does, in both (`most` is what one of them may move) and by as much again in the two; a table that doubles does it at
    least once, by more. One late step - an allocation of Windows' or the runtime's own, made once, that fell there - does neither."""
    return min(more) > most or sum(more) >= grew


def quantum(found: dict, name: str) -> int:
    """What `name` may move from 2N to 4N with nothing kept: the empty loop's own movement, or the floor."""
    return max(QUANTUM[name], int(abs(found["empty"][name][1])))


def under(path: str, known: str) -> bool:
    """Whether `path` is the collection `known` or something its entries hold."""
    return path == known or path.startswith((known + "[", known + " ("))


def judge(found: dict, table: dict | None = None, musts: tuple | None = None, bounded: dict | None = None,
          *, slopes: dict | None = None) -> list[str]:
    """What is wrong with an action's readings, one line each; [] for an action that keeps nothing but what KNOWN says.

    `table` is the known growth (KNOWN by default), `musts` what the action must be seen to do (ACTIONS' by default), and
    `bounded` the caches that let everything go at a size of their own (path: most), whose rise below it is no growth.
    `slopes` gives the window's measured bytes per repetition for counters sampled throughout the stretch."""
    wrong = []
    reps = 2 * found["times"]
    known = (KNOWN if table is None else table).get(found["action"])
    paths = (known["path"],) if known and isinstance(known["path"], str) else (known["path"] if known else ())
    bounded = bounded or {}
    for name in JUDGED + (("given",) if found["quiet"] else ()):
        grew = int(found["growth"][name][1])
        held = HELD.get(found["action"], {}).get(name, 0)
        most = quantum(found, name) + reps * held
        if slopes and name in slopes:
            # The window has a reading per repetition for these numbers. Keep the allowance for the same 2N repetitions.
            slope = slopes[name]
            if slope * reps > most and not (known and name in known["numbers"]):
                wrong.append("%s grew by %.1f bytes a repetition (median; allowance %d over %d repetitions)" % (name, slope, most, reps))
            continue
        if name == "committed" and known and "heaps" in known["numbers"]:
            # Pages hold the blocks: what the known growth adds to the blocks is not growth of the pages a second time.
            most += max(0, int(found["growth"]["heaps"][1]))
        if grew > most and not (known and name in known["numbers"]):
            more = found.get("again", {}).get("growth", {}).get(name)
            if more and not lasting(grew, more, most):
                found.setdefault("once", []).append("%s rose once, by %d, and then by %d and %d over %d repetitions each" % (name, grew, *more, reps))
                continue
            wrong.append("%s grew by %d over %d repetitions (%.1f each; quantum %d)" % (name, grew, reps, grew / reps, most)
                         + (" and then by %d and %d over %d each" % (*more, reps) if more else ""))
    named = []
    for one in sorted(found["rising"], key=lambda each: (len(each["path"]), each["path"])):
        # What a collection named here holds rises with it: the one leak is named once.
        if any(under(one["path"], path) for path in paths + tuple(named)):
            continue
        if one["path"] in bounded and one["4n"] <= bounded[one["path"]]:
            continue
        more = found.get("again", {}).get("counts", {}).get(one["path"])
        if more and not lasting(one["4n"] - one["2n"], [more[0] - one["4n"], more[1] - more[0]], 0):
            found.setdefault("once", []).append("%s rose once: %d, %d, %d and then %d, %d" % (one["path"], one["n"], one["2n"], one["4n"], *more))
            continue
        named.append(one["path"])
        wrong.append("%s rose: %d, %d, %d" % (one["path"], one["n"], one["2n"], one["4n"]) + (" and then %d, %d" % tuple(more) if more else ""))
    for path in paths:
        if path not in [one["path"] for one in found["rising"]]:
            wrong.append("%s no longer grows: take it out of KNOWN (%s)" % (path, known["fix"]))
    wrong += ["the walk of the object graph was cut short: " + limit for limit in found["limits"]]
    wrong += ["the surface logged: " + line for line in found["said"]]
    musts = ACTIONS[found["action"]][1] if musts is None else musts
    wrong += ["never did: " + call for call in musts if not found["calls"].get(call)]
    return wrong


def line(found: dict) -> str:
    def number(name):
        if name in found.get("native slopes", {}):
            limit = quantum(found, name) / (2 * found["times"]) + HELD.get(found["action"], {}).get(name, 0)
            return "%s median %+.1f/%.1f B/rep" % (name, found["native slopes"][name], limit)
        return "%s %+d/%d" % (name, found["growth"][name][1], quantum(found, name))

    grew = ", ".join(number(name) for name in JUDGED + (("given",) if found["quiet"] else ()))
    return "%-7s N=%-5d %5.1f s  %s  | private %+d KiB, %d objects, %d paths" % (
        found["action"], found["times"], found["seconds"], grew, found["growth"]["private"][1] / 1024, found["objects"], found["paths"]) + "".join(
            "\n    measured again: " + once for once in found.get("once", ()))


def main(arguments=None) -> int:
    parser = argparse.ArgumentParser(description="Repeat the host's surfaces and name what grows.")
    parser.add_argument("--action", action="append", choices=sorted(ACTIONS), help="one action (again for more); all by default")
    parser.add_argument("--times", type=int, help="N, a multiple of %d (4N repetitions in all); each action's own by default" % TURN)
    parser.add_argument("--json", action="store_true", help="every reading, as JSON")
    parser.add_argument("--plant", choices=sorted(PLANTS), help="with a leak planted in a scratch copy of the sources")
    parser.add_argument("--coverage", action="store_true", help="what in the app repeats and is not repeated here yet")
    options = parser.parse_args(arguments)
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    lowered()
    if options.coverage:
        import test_repeat_coverage
        return 0 if test_repeat_coverage.report() else 1
    failed, every = False, []
    with tempfile.TemporaryDirectory(prefix="car-repeat-") as scratch:
        folder = Path(scratch)
        started = time.monotonic()
        exe, task = build(folder, plants=options.plant is not None), given(folder)
        print("built in %.1f s" % (time.monotonic() - started), file=sys.stderr)
        for action in options.action or list(ACTIONS):
            found = run(exe, task, action, options.times, options.plant)
            found["wrong"] = judge(found)
            failed = failed or bool(found["wrong"])
            every.append(found)
            if not options.json:
                print(line(found))
                for wrong in found["wrong"]:
                    print("    " + wrong)
    if options.json:
        print(json.dumps(every, ensure_ascii=False, indent=1))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
