"""CODEX_AR_CORE=rust: the drawing half's plans and motion, as the C# host's (S6.4f, P6-DESIGN 3.4 "drawn").

`shim.install()` calls `install(module)` as the modules of MODULES load, and each named function there is replaced by one
that asks the host's own C# (src/gui/host.sources' [surface] files, compiled with PlanProbe.cs beside this file into one
process the run shares): the icon's frames and colours (TrayMotion), the popup's light and glides (PopupMotion), where the
popup goes, what a point hits and where focus goes (PopupPlace), the lifts and wells (SurfaceElevation), and the popup's
layout, which goes through the render mode itself (SurfaceRender.RunJob, the same job tests/test_surface_parity.py builds).

How a layout is asked (the plan proxy of S6.4's notes): the test's call is made once on the reference with its `measure`
wrapped, so every measure question the layout asks and the test's answer are recorded as the job's table, keyed as the C#
asks it (SurfaceText.Measure: the role, the text or " ", the width at least 1, DrawTextW's flags); the render mode lays the
case out from that table and nothing else; the C# plan's dump is rebuilt as the reference's plan object (tuples where the
reference has tuples, a float where it has a float) and handed to the test, so the test's own assertions run on the C#.
Only the containers' kinds come from the reference's plan; every value, every item and their order are the C#'s.

Only a test's own call is routed (the caller's module is a `test_*` one): the Python product's own callers (its window,
its renderer) keep Python's, since the window is what the host replaces and is held by the window rows. A routed call is
counted per test (CAR_PLAN_PROXY_REPORT=<file> appends the counts at exit), so a test is "on the host" only when its count
is not zero. Nothing falls back to Python: a question the C# refuses raises.

Self-contained: stdlib only at import (it loads by path before anything is on sys.path).
"""
from __future__ import annotations

import atexit
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import unittest

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
_POPEN = subprocess.Popen


def _lane_popen():
    """The lane's own process start (seat corefix): the shim's, taken before any test ran, so a test that patches
    subprocess.Popen to refuse or count the product's starts (wiregolden's ProcessRefused) never meets this harness's."""
    taken = getattr(sys.modules.get("rustdiff_shim"), "lane_popen", None)
    return (taken() if callable(taken) else None) or _POPEN


ROOT = Path(__file__).resolve().parents[2]
DRIVER = Path(__file__).resolve().with_name("PlanProbe.cs")
CSC = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET" / "Framework64" / "v4.0.30319" / "csc.exe"
GROUPS = ("contract", "surface", "generated")
DT_CALCRECT, DT_NOPREFIX, DT_WORDBREAK, DT_EDITCONTROL, DT_SINGLELINE = 0x400, 0x800, 0x10, 0x2000, 0x20
CALLS: dict = {}
BY_TEST: dict = {}


# ------------------------------------------------------------------------------------------- the probe process
def sources() -> list:
    """src/gui/host.sources' [contract], [surface] and [generated] files in order (each once), then PlanProbe.cs."""
    groups, group = {}, None
    for line in (ROOT / "src" / "gui" / "host.sources").read_text(encoding="utf-8").splitlines():
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        if line.startswith("[") and line.endswith("]"):
            group = line[1:-1]
        else:
            groups.setdefault(group, []).append(ROOT / line)
    found = []
    for name in GROUPS:
        for path in groups.get(name, []):
            if path not in found:
                found.append(path)
    return found + [DRIVER]


def executable() -> Path:
    files = sources()
    digest = hashlib.sha256()
    for path in files:
        digest.update(path.name.encode("utf-8") + b"\0" + path.read_bytes())
    folder = Path(tempfile.gettempdir()) / "car-plan-host" / digest.hexdigest()[:16]
    exe = folder / "plan-probe.exe"
    if not exe.is_file():
        folder.mkdir(parents=True, exist_ok=True)
        building = folder / ("building-%d.exe" % os.getpid())
        done = subprocess.run([str(CSC), "-nologo", "-target:exe", "-platform:x64", "-warnaserror", "-optimize+",
                               "-out:%s" % building, "-r:System.dll", "-r:System.Drawing.dll"] + [str(p) for p in files],
                              capture_output=True, timeout=600, creationflags=NO_WINDOW)
        if done.returncode != 0:
            raise RuntimeError("the surfaces do not compile with PlanProbe.cs:\n%s" % done.stdout.decode("utf-8", "replace"))
        os.replace(building, exe)
    return exe


class HostRefused(RuntimeError):
    """The C# refused a question: `kind` is its exception's class (ArgumentException, KeyNotFoundException, ...)."""

    def __init__(self, op, error):
        super().__init__("the host refused %s: %s" % (op, error))
        self.kind = error.split(":", 1)[0]


class Probe:
    """PlanProbe.exe as one process the run shares, with every home pointed into a folder of its own and no Codex."""

    def __init__(self):
        self.lock, self.process = threading.Lock(), None

    def ask(self, op: str, _callbacks=None, **fields):
        """The host's answer to one question. `_callbacks` are the test's own callables the C# may ask back while it
        answers ({"ask": name, "args"} out, the callable's answer or what it raised back); what one of them raised is
        raised again here once the C# has refused the question."""
        raised = []
        with self.lock:
            if self.process is None:
                home = tempfile.mkdtemp(prefix="car-plan-proxy-")
                environment = {name: value for name, value in os.environ.items() if name != "CODEX_AR_CORE"}
                environment.update({name: home for name in ("USERPROFILE", "HOME", "APPDATA", "LOCALAPPDATA", "CODEX_HOME")})
                environment["CODEX_AUTO_RESUME_CODEX_EXE"] = str(Path(home) / "no-codex" / "codex.exe")
                self.process = _lane_popen()([str(executable())], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                                stderr=subprocess.DEVNULL, env=environment, creationflags=NO_WINDOW)
                atexit.register(self.stop)
            self.process.stdin.write((json.dumps(dict(fields, op=op), ensure_ascii=True) + "\n").encode("utf-8"))
            self.process.stdin.flush()
            while True:
                line = self.process.stdout.readline()
                if not line:
                    break
                found = json.loads(line.decode("utf-8"))
                if "ask" not in found:
                    break
                try:
                    reply = {"answer": (_callbacks or {})[found["ask"]](*found["args"])}
                except Exception as exc:                # handed back to the C#, and raised again below
                    raised.append(exc)
                    reply = {"raise": "%s: %s" % (type(exc).__name__, exc)}
                self.process.stdin.write((json.dumps(reply, ensure_ascii=True) + "\n").encode("utf-8"))
                self.process.stdin.flush()
        if not line:
            raise RuntimeError("the plan probe ended")
        if "error" in found:
            if raised:
                raise raised[0]
            raise HostRefused(op, found["error"])
        return found["ok"]

    def stop(self):
        process, self.process = self.process, None
        if process is not None:
            try:
                process.stdin.close()
                process.wait(timeout=20)
            except Exception:
                process.kill()
        if os.environ.get("CAR_PLAN_PROXY_REPORT") and (CALLS or BY_TEST):
            with open(os.environ["CAR_PLAN_PROXY_REPORT"], "a", encoding="utf-8") as out:
                out.write(json.dumps({"pid": os.getpid(), "calls": CALLS, "tests": BY_TEST}, sort_keys=True) + "\n")


PROBE = Probe()


def _test_frame(depth: int):
    """The frame that called the proxy, when it is a test module's; else None (the product's own callers keep Python's)."""
    frame = sys._getframe(depth)
    return frame if frame.f_globals.get("__name__", "").startswith("test_") else None


def _count(op: str, frame) -> None:
    CALLS[op] = CALLS.get(op, 0) + 1
    while frame is not None:
        owner = frame.f_locals.get("self")
        if isinstance(owner, unittest.TestCase):
            ident = owner.id()
            BY_TEST.setdefault(ident, {})
            BY_TEST[ident][op] = BY_TEST[ident].get(op, 0) + 1
            return
        frame = frame.f_back


def ask(op: str, **fields):
    _count(op, sys._getframe(2))
    found = PROBE.ask(op, **fields)
    return _mutated(op, fields, found) if os.environ.get("CAR_PLAN_MUTATE") else found


def _plan_of(op, fields, found):
    if op in ("layout_kept", "renderer_layout", "tip_layout_kept", "renderer_menu_layout", "menu_layout_kept",
              "menu_mirror_kept", "mirror_kept"):
        return found["dump"]
    if op != "render" or fields["case"]["surface"] not in ("popup", "card"):
        return None
    return found["plan"] if fields["case"]["surface"] == "card" else found


def _mutated(op, fields, found):
    """CAR_PLAN_MUTATE=<rule>: one answer of the host broken on purpose, for the mutation checks (a test that still passes
    with it held nothing of that answer). Never set outside them."""
    rule = os.environ["CAR_PLAN_MUTATE"]
    plan = _plan_of(op, fields, found)
    texts = [item for item in (plan or {}).get("items", []) if item.get("kind") == "text"]
    if rule == "drop" and plan and plan["items"]:
        plan["items"].pop()
    elif rule == "shift" and plan:
        for item in plan["items"]:
            if item.get("rect"):
                item["rect"][0] += 1
    elif rule == "colour" and texts:
        texts[0]["colour"] = "muted" if texts[0].get("colour") != "muted" else "ink"
    elif rule == "text" and texts:
        texts[0]["text"] = texts[0]["text"] + "x"
    elif rule == "frame" and op == "icon_frame":
        found = [found[0], found[1] - 1 if found[1] > 0 else 1]
    elif rule == "frame_at" and op == "icon_frame" and fields["elapsed"]:
        found = [found[0], found[1] - 1 if found[1] > 0 else 1]
    elif rule == "scene" and plan:
        plan["items"].append({"kind": "scene", "rect": list(plan["card"]), "look": "birthday"})
    elif rule == "step" and op == "shadow_step":
        found = found + 1
    elif rule == "turn" and op == "icon_turn" and found is not None:
        found = found + 1.0
    elif rule == "noarrow" and plan:                 # (ui2) a submenu's item without its arrow
        for item in plan["items"]:
            item.pop("arrow", None)
            if item.get("submenu"):
                item["submenu"] = False
    elif rule == "rtlflip" and plan and op != "render":     # (ui2) a plan read the other way
        plan["rtl"] = not plan.get("rtl")
    elif rule == "textshrink" and plan:              # (ui2) an item's words given less room than they take
        for item in plan["items"]:
            if item.get("text_rect"):
                item["text_rect"][2] -= 1
    elif rule == "alignflip" and texts:            # (ui2) every line aligned to the other side
        for item in texts:
            item["align"] = {"left": "right", "right": "left"}.get(item.get("align"), item.get("align"))
    elif rule == "chipdrop" and plan:                # (ui2) no edition chip
        plan["items"] = [item for item in plan["items"] if item.get("kind") != "chip" and item.get("role") != "chip"]
    elif rule == "widen" and plan and plan.get("size"):   # (ui2) a card wider than it was laid out
        plan["size"][0] += 50
    elif rule == "halostate" and plan:               # (ui2) the light in another state
        for item in plan["items"]:
            if item.get("kind") == "halo":
                item["state"] = "idle" if item.get("state") != "idle" else "waiting"
    elif rule == "halostill" and op == "halo" and fields.get("elapsed"):
        found = ask("halo", **dict(fields, elapsed=0.0))     # (ui2) a light that does not breathe
    elif rule == "halo" and op == "halo" and found is not None:
        found["dim"] = found["dim"] + 0.01
    elif rule == "place" and op == "place":
        found = [found[0] + 1, found[1], found[2]]
    elif rule == "edge" and op == "taskbar_edge":
        found = "top" if found != "top" else "bottom"
    elif rule == "glide" and op in ("glide_amount", "next_glides"):
        found = [found[0] + 0.01, found[1]] if op == "glide_amount" else found[:-1]
    elif rule == "wellhalf" and op == "well_coverage":
        # seat ui4: a well shaded at half its depth everywhere (the inset model the dark card's test reads row by row)
        found["coverage"] = [level // 2 for level in found["coverage"]]
    elif rule == "mask" and op in ("lift_coverage", "well_coverage"):
        found["coverage"] = [255 - level if index == len(found["coverage"]) // 2 else level
                             for index, level in enumerate(found["coverage"])]
    elif rule == "life" and op == "render" and fields["case"]["surface"] == "card_life":
        found[-1][1] = {"enter": "hold", "hold": "exit", "exit": "gone", "gone": "hold"}.get(found[-1][1], found[-1][1])
    elif rule == "stack" and op == "stack_positions" and found[0]:
        found[0][0] = [found[0][0][0] + 1, found[0][0][1]]
    elif rule == "shadow" and op in ("float_shadows", "recipe_shadows") and found:
        found = found[:-1]
    elif rule == "entrance" and op == "entrance":
        found["alpha"] = found["alpha"] * 0.5
    elif rule == "rise" and op == "entrance":
        found["offset"] = 0.0
    elif rule == "symbolface" and op == "font_candidates" and found:
        found = [["Marlett", each[1]] for each in found]
    elif rule == "face" and op in ("font_faces", "font_candidates") and len(found) > 1:
        found = found[::-1]
    elif rule == "facefirst" and op in ("font_faces", "font_candidates") and found:
        found = [["Arial", each[1]] if isinstance(each, list) else "Arial" for each in found[:1]] + found[1:]
    elif rule == "facefirst" and op == "renderer_fonts" and found:
        found["faces"] = {role: face + " Light" for role, face in found["faces"].items()}
    elif rule == "open" and op in ("opening", "closing"):
        found = [found[0] + 1] + found[1:]
    elif rule == "open" and op == "face_amount":
        found = [found[0] + 0.01, found[1]]
    elif rule == "size" and op == "role_size":
        found = found + 1
    elif rule == "contrast" and op == "contrast_colour":
        found = "GrayText" if found != "GrayText" else "WindowText"
    elif rule == "images" and op == "renderer_images" and found:
        found = found[:-1]
    elif rule == "sceneedge" and plan:
        for item in plan["items"]:
            if item.get("kind") == "scene" and item.get("rect"):
                item["rect"][2] -= 1
    elif rule == "sceneshown" and plan:
        for item in plan["items"]:
            if item.get("kind") == "scene":
                item["scene_shown"] = False
    elif rule == "widen" and op in ("layout_kept", "renderer_layout"):
        for item in found["dump"]["items"]:
            if item.get("kind") in ("scene", "band") and item.get("rect"):
                item["rect"][0] -= 1
    elif rule == "face" and op == "message_face":
        found = (found or "") + " Light"
    elif rule == "theme" and op in ("theme_choice", "effective_theme", "appearance", "design_choice", "theme_setting",
                                    "design_setting"):
        found = {"light": "dark", "dark": "light", "system": "light", "contrast": "light", "soft": "classic"}.get(found, "soft")
    elif rule == "theme" and op == "reduced_motion":
        found = not found
    elif rule == "corner" and op == "corner_coverage" and found:
        middle = found[len(found) // 2]
        middle[len(middle) // 2] = 255 - middle[len(middle) // 2]
    elif rule == "cornerall" and op == "corner_coverage":
        found = [[255 - level if 0 < level < 255 else level for level in row] for row in found]
    elif rule == "premultiply" and op == "premultiply":
        found = [min(255, level + 1) if index % 4 != 3 else level for index, level in enumerate(found)]
    elif rule == "sweepreach" and plan:              # (ui3) a sweep's band narrower than half the light
        for item in plan["items"]:
            if item.get("kind") == "halo" and item.get("sweep_reach") is not None:
                item["sweep_reach"] = item["radius"] * 0.25
    elif rule == "spill" and plan and plan.get("card") and texts:   # (ui3) a line running past the card's right edge
        texts[-1]["rect"][2] = plan["card"][2] + 1
    elif rule == "textshort" and texts:              # (ui3) every wrapped line given a pixel less than it needs
        for item in texts:
            if item.get("wrap") and item.get("rect"):
                item["rect"][3] -= 1
    elif rule == "animates" and op == "animates":    # (ui3) a light that runs where it holds, and holds where it runs
        found = not found
    elif rule == "tileground" and op == "tile_ground":   # (ui3) a tile on another ground
        found = "#010203" if found != "#010203" else "#030201"
    elif rule == "mixed" and op == "mixed":          # (ui3) a face a level off the way between its colours
        found = [min(255, found[0] + 1) if found[0] < 255 else 254] + list(found[1:])
    elif rule == "facelength" and op == "face_length":   # (ui3) a face a millisecond longer
        found = found + 1
    elif rule == "lines" and op == "renderer_lines" and isinstance(found, str) and found:   # (ui3) a line broken elsewhere
        found = found.replace("\n", " ", 1) if "\n" in found else found[:len(found) // 2] + "\n" + found[len(found) // 2:]
    elif rule == "facecolours" and op == "renderer_face_colours":   # (ui3) a button's fill a level off
        found = [[found[0][0] + 1 if found[0][0] < 255 else 254] + list(found[0][1:]), found[1]]
    return found


def _picture(found) -> bytes:
    """The BGRA picture the probe wrote and answered by path, read and let go; CAR_PLAN_MUTATE=pixels hands it back
    mirrored left to right and =ink with every colour byte three steps darker, for the mutation checks."""
    path = Path(found["file"])
    data = path.read_bytes()
    path.unlink()
    if len(data) != found["bytes"]:
        raise RuntimeError("the plan probe's picture %s is not the one it answered" % path)
    rule = os.environ.get("CAR_PLAN_MUTATE")
    if rule == "pixels":
        width, row = int(found["width"]), int(found["width"]) * 4
        data = b"".join(b"".join(data[start + 4 * (width - 1 - x):start + 4 * (width - x)] for x in range(width))
                        for start in range(0, len(data), row))
    elif rule == "alpha":
        # a clear pixel made faintly opaque, and a part-clear one's blue above its alpha (no longer premultiplied)
        changed = bytearray(data)
        for index in range(3, len(changed), 4):
            if changed[index] == 0:
                changed[index] = 1
            elif changed[index] < 255:
                changed[index - 3] = min(255, changed[index] + 1)
        data = bytes(changed)
    elif rule == "ink":
        data = bytes(level - 3 if index % 4 != 3 and level >= 3 else level for index, level in enumerate(data))
    elif rule == "holes" and len(data) >= 4:          # (ui2) one pixel in the middle no longer whole
        changed = bytearray(data)
        middle = (len(changed) // 8) * 4 + 3
        changed[middle] = min(changed[middle], 254) if changed[middle] else 0
        data = bytes(changed)
    elif rule == "vflip":                            # (ui2) the picture upside down
        row = int(found["width"]) * 4
        data = b"".join(data[start:start + row] for start in range(len(data) - row, -1, -row))
    return data


# ------------------------------------------------------------------------------------------- JSON in, objects out
def wire(value):
    """A Python value as the probe reads it: tuples as lists, everything else as it is."""
    if isinstance(value, (list, tuple)):
        return [wire(each) for each in value]
    if isinstance(value, dict):
        return {key: wire(each) for key, each in value.items()}
    if isinstance(value, (bytes, bytearray)):
        return list(value)
    return value


def shaped(found, like):
    """The C#'s value with the reference's container kinds: a list where the reference has a tuple becomes a tuple, an
    integral number where it has a float becomes a float. Every value, length and key is the C#'s own."""
    if isinstance(found, list):
        kind = tuple if isinstance(like, tuple) else list
        likes = list(like) if isinstance(like, (list, tuple)) else []
        return kind(shaped(each, likes[index] if index < len(likes) else _sibling(likes, each))
                    for index, each in enumerate(found))
    if isinstance(found, dict):
        likes = like if isinstance(like, dict) else {}
        return {key: shaped(each, likes.get(key)) for key, each in found.items()}
    if isinstance(found, int) and not isinstance(found, bool) and isinstance(like, float):
        return float(found)
    return found


def _sibling(likes, each):
    """A template for an item past the reference's end: the reference's last item of the same kind, if any."""
    for like in reversed(likes):
        if isinstance(like, dict) and isinstance(each, dict) and like.get("kind") == each.get("kind"):
            return like
    return likes[-1] if likes else None


def target_of(found, candidates=()):
    """A target the C# answered as JSON, as the Python object it stands for: the first candidate the test handed in that
    is the same value, else the reference's tuple."""
    for candidate in candidates:
        if wire(candidate) == found:
            return candidate
    return tuple(found) if isinstance(found, list) else found


def _number(value):
    return float(value) if isinstance(value, (int, float)) and not isinstance(value, bool) else value


# ------------------------------------------------------------------------------------------- the proxies
def _replace(module, name, make):
    original = getattr(module, name)
    proxy = make(original)

    def routed(*args, **kwargs):
        if _test_frame(2) is None:
            return original(*args, **kwargs)
        return proxy(*args, **kwargs)

    routed.rust_core = "host"
    routed.__wrapped__ = original
    routed.__doc__ = original.__doc__
    routed.__name__ = name
    setattr(module, name, routed)


def _tray_motion(module):
    """The icon's frames, its clock and its colours (src/gui/TrayMotion.cs)."""
    def frame(original):
        def icon_frame(state, elapsed_ms, since_entered_ms=None, *, reduced=False, fine=1):
            return tuple(ask("icon_frame", state=state, elapsed=float(elapsed_ms), reduced=bool(reduced), fine=int(fine)))
        return icon_frame

    def frame_ms(original):
        def icon_frame_ms(state, elapsed_ms, since_entered_ms=None, *, reduced=False, fine=1):
            found = ask("icon_frame_ms", state=state, elapsed=float(elapsed_ms), reduced=bool(reduced), fine=int(fine))
            return found
        return icon_frame_ms

    def turn(original):
        def icon_turn(state, elapsed_ms):
            found = ask("icon_turn", state=state, elapsed=float(elapsed_ms))
            return None if found is None else float(found)
        return icon_turn

    def brand_state(original):
        def icon_brand_state(state):
            return ask("icon_brand_state", state=state)
        return icon_brand_state

    def head(original):
        def icon_head_colour(state):
            return tuple(ask("icon_head_colour", state=state))
        return icon_head_colour

    def level(original):
        def icon_level_colour(colour, level):
            return tuple(ask("icon_level_colour", colour=wire(colour), level=float(int(level))))
        return icon_level_colour

    def allowed(original):
        def icon_motion_allowed(*, reduced=False, contrast=False, battery_saver=False, locked=False, hidden=False,
                                frames=True):
            return ask("icon_motion_allowed", reduced=bool(reduced), contrast=bool(contrast),
                       battery_saver=bool(battery_saver), locked=bool(locked), hidden=bool(hidden), frames=bool(frames))
        return icon_motion_allowed

    for name, make in (("icon_frame", frame), ("icon_frame_ms", frame_ms), ("icon_turn", turn),
                       ("icon_brand_state", brand_state), ("icon_head_colour", head), ("icon_level_colour", level),
                       ("icon_motion_allowed", allowed)):
        _replace(module, name, make)


def _popup_motion(module):
    """The status light and the glides (src/gui/PopupMotion.cs)."""
    def halo(original):
        def halo(state, elapsed_ms, since_entered_ms=None, *, reduced=False, design="soft"):
            found = ask("halo", state=state, elapsed=float(elapsed_ms), reduced=bool(reduced), design=design)
            if found is None:
                return None
            return {key: (None if value is None else float(value)) for key, value in found.items()}
        return halo

    def animates(original):
        def animates(state, since_entered_ms=0, *, reduced=False):
            return ask("animates", state=state, reduced=bool(reduced))
        return animates

    def opening(original):
        def opening(elapsed_ms, rise):
            alpha, below, arrived = ask("opening", elapsed=float(elapsed_ms), rise=int(rise))
            return alpha, below, bool(arrived)
        return opening

    def closing(original):
        def closing(elapsed_ms, alpha):
            found, gone = ask("closing", elapsed=float(elapsed_ms), alpha=int(alpha))
            return found, bool(gone)
        return closing

    def face_amount(original):
        def face_amount(face, now_ms):
            started, _, length = face
            amount, over = ask("face_amount", started=float(started), length=float(length), now=float(now_ms))
            return float(amount), bool(over)
        return face_amount

    def face_length(original):
        def face_length(before, after):
            return ask("face_length", before=before, after=after)
        return face_length

    def mixed(original):
        def mixed(one, other, amount):
            return tuple(ask("mixed", one=wire(one), other=wire(other), amount=float(amount)))
        return mixed

    def glide_amount(original):
        def glide_amount(glide, now_ms):
            amount, over = ask("glide_amount", glide=[float(part) for part in glide], now=float(now_ms))
            return _number(amount), bool(over)
        return glide_amount

    def next_glides(original):
        def next_glides(seen, previous, glides, now_ms, *, animate=True):
            keys = list(seen) + list(previous or ()) + list(glides)
            found = ask("next_glides", seen=[[wire(key), bool(value)] for key, value in seen.items()],
                        previous=None if previous is None else [[wire(key), bool(value)] for key, value in previous.items()],
                        glides=[[wire(key), [float(part) for part in glide]] for key, glide in glides.items()],
                        now=float(now_ms), animate=bool(animate))
            return {target_of(key, keys): tuple(float(part) for part in glide) for key, glide in found}
        return next_glides

    for name, make in (("halo", halo), ("animates", animates), ("opening", opening), ("closing", closing),
                       ("face_amount", face_amount), ("face_length", face_length), ("mixed", mixed),
                       ("glide_amount", glide_amount), ("next_glides", next_glides)):
        _replace(module, name, make)


def _placement(module):
    """Where the popup goes, what a point hits, where focus goes (src/gui/PopupPlace.cs)."""
    def rect(value):
        return None if value is None else [int(part) for part in value]

    def taskbar_edge(original):
        def taskbar_edge(work, monitor, anchor=None):
            return ask("taskbar_edge", work=rect(work), monitor=rect(monitor), anchor=rect(anchor))
        return taskbar_edge

    def place(original):
        def place(size, work, monitor, icon=None, cursor=None, gap=12):
            x, y, edge = ask("place", size=rect(size), work=rect(work), monitor=rect(monitor), icon=rect(icon),
                             cursor=rect(cursor), gap=int(gap))
            return x, y, edge
        return place

    def hit_test(original):
        def hit_test(targets, x, y):
            targets = list(targets)
            found = ask("hit_test", targets=[[wire(target), rect(box)] for target, box in targets], x=int(x), y=int(y))
            return None if found is None else target_of(found, [target for target, _ in targets])
        return hit_test

    def focus_order(original):
        def focus_order(targets):
            targets = list(targets)
            found = ask("focus_order", targets=[[wire(target), rect(box)] for target, box in targets])
            return [target_of(each, [target for target, _ in targets]) for each in found]
        return focus_order

    def next_focus(original):
        def next_focus(order, current, backwards=False):
            order = list(order)
            found = ask("next_focus", order=[wire(each) for each in order], current=wire(current), backwards=bool(backwards))
            return None if found is None else target_of(found, order)
        return next_focus

    for name, make in (("taskbar_edge", taskbar_edge), ("place", place), ("hit_test", hit_test),
                       ("focus_order", focus_order), ("next_focus", next_focus)):
        _replace(module, name, make)


def _elevation(module):
    """The lifts and the wells (src/gui/SurfaceElevation.cs). The C# keeps a mask by the box it is made from (its `Key`); here
    each key's mask is one Python object kept in the module's own `_MASKS` under ("host", key), so a test that clears
    `_MASKS` starts both afresh and `is` holds exactly where the C# made one mask of two bodies."""
    def mask(found):
        key = ("host", found["key"])
        kept = module._MASKS.get(key)
        if kept is not None:
            return kept
        made = {"key": found["key"], "width": found["width"], "height": found["height"],
                "centre": tuple(found["centre"]), "extent": found["extent"], "coverage": bytes(found["coverage"])}
        module._MASKS[key] = made
        return made

    def smoothing_of(value):
        return None if value is None else float(value)

    def lift(original):
        def lift_coverage(width, height, radius, blur, smoothing=None):
            return mask(ask("lift_coverage", width=int(width), height=int(height), radius=float(radius), blur=float(blur),
                            smoothing=smoothing_of(smoothing)))
        return lift_coverage

    def well(original):
        def well_coverage(width, height, radius, blur, dx, dy, smoothing=None):
            return mask(ask("well_coverage", width=int(width), height=int(height), radius=float(radius), blur=float(blur),
                            dx=float(dx), dy=float(dy), smoothing=smoothing_of(smoothing)))
        return well_coverage

    def step(original):
        def shadow_step(value):
            return ask("shadow_step", value=float(value))
        return shadow_step

    def recipe(original):
        def recipe_shadows(recipe, theme="light", design="soft"):
            return tuple(module.brand.Shadow(*each) for each in ask("recipe_shadows", recipe=recipe, theme=theme, design=design))
        return recipe_shadows

    def ground(original):
        def tile_ground(theme="light", design="soft"):
            return ask("tile_ground", theme=theme, design=design)
        return tile_ground

    for name, make in (("lift_coverage", lift), ("well_coverage", well), ("shadow_step", step), ("recipe_shadows", recipe),
                       ("tile_ground", ground)):
        _replace(module, name, make)


def _flags(wrap) -> int:
    return DT_CALCRECT | DT_NOPREFIX | ((DT_WORDBREAK | DT_EDITCONTROL) if wrap else DT_SINGLELINE)


def _recorded(original, case_of, pick=None):
    """A layout(vm, scale, measure, ...) asked of the render mode: the reference's call made once with `measure` wrapped,
    every question and the test's answer recorded as the job's table (keyed as SurfaceText.Measure asks it), the case
    `case_of(vm, scale)` laid out from that table alone, and the C#'s plan (`pick` of the case's answer) handed back in
    the reference's container kinds."""
    def layout(vm, scale, measure, *rest):
        table = {}

        def recorded(role, text, at, wrap):
            found = measure(role, text, at, wrap)
            table[(role, text if text else " ", max(1, int(at)), _flags(wrap))] = (int(found[0]), int(found[1]))
            return found
        reference = original(vm, scale, recorded, *rest)
        rows = [[role, text, at, flags, w, h] for (role, text, at, flags), (w, h) in table.items()]
        case = case_of(vm, scale)
        return _kept(ask("layout_kept", surface=case["surface"], vm=case["vm"], scale=case["scale"], locale=case["locale"],
                         measure=rows), reference)
    return layout


class HostPlan(dict):
    """A plan the C# laid out (its dump in the reference's container kinds) and the handle the plan probe keeps the C#'s
    own plan by, so a renderer of the host can draw it. A plan the test changed after it was handed out is drawn by no
    host: `handle_of` refuses it (nothing falls back to Python)."""

    def __init__(self, plan, handle):
        super().__init__(plan)
        self.handle = handle
        self.sealed = _seal(self)


def _seal(plan) -> str:
    return json.dumps(wire(plan), ensure_ascii=True)


def _kept(found, reference) -> HostPlan:
    """layout_kept's or renderer_layout's answer as the reference's plan object, kept by its handle."""
    return HostPlan(shaped(found["dump"], reference), found["plan"])


def handle_of(plan):
    if not isinstance(plan, HostPlan):
        raise TypeError("the host draws only a plan it laid out itself (this one is a %s)" % type(plan).__name__)
    if _seal(plan) != plan.sealed:
        raise TypeError("the host draws its plan as it laid it out; this one was changed after")
    return plan.handle


def _layout(module):
    """The popup's layout (src/gui/PopupLayout.cs), through the render mode's `popup` case in a language written left to
    right with no breaking of its own (so the case is layout.layout's, not Renderer.layout's mirror), and share_columns."""
    def layout(original):
        inner = _recorded(original, lambda vm, scale: {"surface": "popup", "vm": wire(vm), "scale": float(scale),
                                                        "locale": "en", "table": "t"})

        def layout(vm, scale, measure, width=module.WIDTH):
            if width != module.WIDTH:
                raise TypeError("the render mode lays the popup out at its own width only (layout.WIDTH)")
            return inner(vm, scale, measure)
        return layout

    def share(original):
        def share_columns(available, needs):
            return ask("share_columns", available=int(available), needs=[int(need) for need in needs])
        return share_columns

    _replace(module, "layout", layout)
    _replace(module, "share_columns", share)


class _HostCardMotion:
    """notice_card.CardMotion as the C#'s CardMotion (src/gui/CardPlan.cs), by replay: every step the test took is sent again
    as the render mode's `card_life` case, and what a step returns and the state read after it (phase, since, hold_left,
    from_alpha, exit_ms, paused, final, gone) are the last step's. The constructor's own inputs (reduced, hold_ms) read
    back as given; anything else read or assigned is refused, never answered by Python."""

    STATE = ("phase", "since", "hold_left", "from_alpha", "exit_ms", "paused", "final")
    module = None

    def __init__(self, now_ms, *, hold_ms=None, reduced=False, position=None):
        hold = float(self.module.HOLD_MS if hold_ms is None else hold_ms)
        object.__setattr__(self, "_steps", [["new", float(now_ms), "inf" if hold == float("inf") else hold, bool(reduced),
                                             wire(position)]])
        object.__setattr__(self, "_inputs", {"reduced": bool(reduced), "hold_ms": max(0.0, hold)})
        object.__setattr__(self, "_last", self._run())

    def _run(self):
        return ask("render", case={"surface": "card_life", "steps": self._steps})[-1]

    def _step(self, *step):
        self._steps.append(list(step))
        object.__setattr__(self, "_last", self._run())
        return self._last[0]

    def __getattr__(self, name):
        if name in self.STATE:
            return self._last[1 + self.STATE.index(name)]
        if name in ("reduced", "hold_ms"):
            return self._inputs[name]
        raise TypeError("the host's CardMotion is asked by replay: %s is not read back" % name)

    def __setattr__(self, name, value):
        raise TypeError("the host's CardMotion is asked by replay: %s cannot be set" % name)

    @property
    def gone(self):
        return self._last[1] == "gone"

    def frame(self, now_ms):
        return _frame(self.module, self._step("frame", float(now_ms)))

    def restart(self, now_ms):
        self._step("restart", float(now_ms))

    def delay(self, ms):
        self._step("delay", float(ms))

    def pause(self, now_ms, paused):
        self._step("pause", float(now_ms), bool(paused))

    def retire(self, now_ms, *, quick=False):
        self._step("retire", float(now_ms), bool(quick))

    def move_to(self, now_ms, target, delay=0):
        self._step("move", float(now_ms), wire(target), float(delay))

    def place(self, now_ms):
        found = self._step("place", float(now_ms))
        return None if found is None else tuple(found)

    def moving(self, now_ms):
        return self._step("moving", float(now_ms))

    def wait_ms(self, now_ms):
        found = self._step("wait", float(now_ms))
        return None if found is None else float(found)


def _frame(module, found):
    return module.Frame(**{key: float(found[key]) for key in ("alpha", "offset", "scale", "depth")})


def _scalar(value):
    """A value the C# can be handed as it is (a number, a bool, None, text); anything else as None, which neither side
    takes for a duration."""
    return value if value is None or isinstance(value, (bool, int, float, str)) else None


def _notice_card(module):
    """The notification card's plan, motion, stack and floating shadow (src/gui/CardPlan.cs)."""
    def floats(found):
        return tuple(module.FloatShadow(*each) for each in found)

    def entrance(original):
        def entrance(elapsed_ms, *, reduced=False):
            return _frame(module, ask("entrance", elapsed=float(elapsed_ms), reduced=bool(reduced)))
        return entrance

    def leaving(original):
        def leaving(elapsed_ms, start_alpha=1.0, *, reduced=False, duration=module.EXIT_MS):
            return float(ask("leaving", elapsed=float(elapsed_ms), start_alpha=float(start_alpha), reduced=bool(reduced),
                             duration=float(duration)))
        return leaving

    def rise(original):
        def rise_vector(edge):
            return tuple(ask("rise_vector", edge=edge if isinstance(edge, str) else None))
        return rise_vector

    def hold(original):
        def hold_ms(message_duration_ms=None):
            value = _scalar(message_duration_ms)
            return float(ask("hold_ms", duration=float(value) if isinstance(value, int) and not isinstance(value, bool)
                             else value))
        return hold_ms

    def direction(original):
        def stack_direction(edge, y, height, work):
            return ask("stack_direction", edge=edge, y=int(y), height=int(height), work=[int(part) for part in work])
        return stack_direction

    def positions(original):
        def stack_positions(sizes, work, monitor, anchor=None, *, gap, spacing):
            found, edge = ask("stack_positions", sizes=wire(sizes), work=wire(work), monitor=wire(monitor), anchor=wire(anchor),
                              gap=int(gap), spacing=int(spacing))
            return [tuple(each) for each in found], edge
        return stack_positions

    def float_shadows(original):
        def float_shadows(theme, design="soft"):
            return floats(ask("float_shadows", theme=theme, design=design))
        return float_shadows

    def shadow_at(original):
        def shadow_at(shadows, depth):
            return floats(ask("shadow_at", shadows=wire(shadows), depth=float(depth)))
        return shadow_at

    def depth_level(original):
        def depth_level(depth):
            return ask("depth_level", depth=float(depth))
        return depth_level

    def shadow_margin(original):
        def shadow_margin(shadows, scale):
            return ask("shadow_margin", shadows=wire(shadows), scale=float(scale))
        return shadow_margin

    def layout(original):
        return _recorded(original, lambda vm, scale: {"surface": "card", "vm": wire(vm), "scale": float(scale), "locale": "en",
                                                      "table": "t"})

    for name, make in (("entrance", entrance), ("leaving", leaving), ("rise_vector", rise), ("hold_ms", hold),
                       ("stack_direction", direction), ("stack_positions", positions), ("float_shadows", float_shadows),
                       ("shadow_at", shadow_at), ("depth_level", depth_level), ("shadow_margin", shadow_margin),
                       ("layout", layout)):
        _replace(module, name, make)

    original = module.CardMotion
    host = type("CardMotion", (_HostCardMotion,), {"module": module, "__doc__": original.__doc__})

    class CardMotion:
        """A test's CardMotion is the host's (by replay); the product's own callers keep Python's."""

        def __new__(cls, *args, **kwargs):
            if _test_frame(2) is None:
                return original(*args, **kwargs)
            return host(*args, **kwargs)

    CardMotion.__wrapped__, CardMotion.rust_core = original, "host"
    module.CardMotion = CardMotion


MODULES = {"codex_auto_resume.ui.tray.motion": _tray_motion, "codex_auto_resume.ui.popup.motion": _popup_motion,
           "codex_auto_resume.ui.popup.placement": _placement, "codex_auto_resume.ui.popup.elevation": _elevation,
           "codex_auto_resume.ui.popup.layout": _layout, "codex_auto_resume.notice_card": _notice_card}


def install(module) -> None:
    """Replace the module's plan and motion functions as it loads; once."""
    if getattr(module, "_rust_plan", False) or module.__name__ not in MODULES:
        return
    MODULES[module.__name__](module)
    module._rust_plan = True


class _Recording:
    """A DLL as the reference's renderer calls it, with SelectObject's font and every DrawTextW(DT_CALCRECT) answer kept."""

    def __init__(self, real, name, table, fonts):
        self.real, self.name, self.table, self.fonts = real, name, table, fonts

    def __getattr__(self, attribute):
        return getattr(self.real, attribute)

    def SelectObject(self, dc, handle):
        self.fonts["current"] = handle
        return self.real.SelectObject(dc, handle)

    def DrawTextW(self, dc, text, count, rect_ref, flags):
        rect = rect_ref._obj
        width = rect.right - rect.left
        found = self.real.DrawTextW(dc, text, count, rect_ref, flags)
        role = self.fonts["roles"].get(self.fonts.get("current"))
        if flags & DT_CALCRECT and role is not None:
            self.table[(role, text, width, flags)] = (rect.right - rect.left, rect.bottom - rect.top)
        return found


def _renderer(module):
    """Renderer.layout(vm, scale, locale), the popup's plan with Korean's breaks and the mirror of a language written right to
    left (src/gui/PopupLayout.cs Plan), through the render mode's `popup` case: the reference's own call is made once with its
    DLLs recorded (this machine's fonts answer it), the case is laid out in `locale` from that table alone."""
    original = module.Renderer.layout

    def layout(self, vm, scale, locale):
        if _test_frame(2) is None:
            return original(self, vm, scale, locale)
        table, fonts = {}, {"roles": {}}
        real = module._dll

        def recording(name):
            return _Recording(real(name), name, table, fonts)
        self.use(locale, scale)
        fonts["roles"] = {handle: role for role, handle in self.fonts.handles.items()}
        module._dll = recording
        try:
            reference = original(self, vm, scale, locale)
        finally:
            module._dll = real
        rows = [[role, text, at, flags, w, h] for (role, text, at, flags), (w, h) in table.items()]
        return _kept(ask("layout_kept", surface="popup", vm=wire(vm), scale=float(scale), locale=locale, measure=rows),
                     reference)

    layout.rust_core, layout.__wrapped__, layout.__doc__ = "host", original, original.__doc__
    module.Renderer.layout = layout


MODULES["codex_auto_resume.ui.popup.renderer"] = _renderer


def _premultiply(module):
    """The card's pixels cut at its corners and premultiplied (src/gui/CardWindow.cs CardCorner.Premultiply)."""
    def premultiply(original):
        def premultiply(pixels, width, height, radius, top=0, smoothing=None):
            if os.environ.get("CAR_PLAN_MUTATE") == "bandtop":
                top = 0                          # the mutation checks: a band cut as if it began at the card's top
            return bytearray(ask("premultiply", pixels=list(pixels), width=int(width), height=int(height), radius=float(radius),
                                 top=int(top), smoothing=None if smoothing is None else float(smoothing)))
        return premultiply
    _replace(module, "premultiply", premultiply)


def _fonts(module):
    """A role's size in a language (src/gui/SurfaceFonts.cs RoleSize)."""
    def role_size(original):
        def role_size(role, locale):
            return ask("role_size", role=role, locale=locale)
        return role_size
    _replace(module, "role_size", role_size)


def _theme(module):
    """A token's High Contrast system colour (src/gui/SurfaceTheme.cs ContrastColour)."""
    def contrast_colour(original):
        def contrast_colour(token):
            return ask("contrast_colour", token=token)
        return contrast_colour
    _replace(module, "contrast_colour", contrast_colour)


_card = MODULES["codex_auto_resume.notice_card"]
MODULES["codex_auto_resume.notice_card"] = lambda module: (_card(module), _premultiply(module))
MODULES["codex_auto_resume.ui.popup.fonts"] = _fonts
MODULES["codex_auto_resume.ui.popup.theme"] = _theme


# ------------------------------------------------------------------------------------------- a renderer of the host's
def _frame_wire(frame):
    if frame is None:
        return None
    return wire(frame._asdict()) if hasattr(frame, "_asdict") else wire(dict(frame))


class _HostCanvas:
    """The host renderer's canvas: its pixels, as the C#'s SurfaceCanvas holds them (premultiplied BGRA, top row first)."""

    def __init__(self, owner):
        self._owner = owner

    def pixels(self) -> bytes:
        data = _picture(ask("renderer_pixels", renderer=self._owner.handle))
        drawn = self._owner._drawn
        if os.environ.get("CAR_PLAN_MUTATE") == "halohole" and self._owner.__dict__.get("_halo_drawn"):
            # the mutation checks (ui3): a breath of the light leaves one pixel of its band see-through
            top, bottom = ask("renderer_halo_rows", renderer=self._owner.handle) or (0, 0)
            width = int(ask("renderer_canvas", renderer=self._owner.handle)[0])
            if bottom > top:
                changed = bytearray(data)
                changed[(top * width + width // 2) * 4 + 3] = 254
                data = bytes(changed)
        if os.environ.get("CAR_PLAN_MUTATE") == "sweeptint" and self._owner.sweep_ms is not None:
            # the mutation checks (ui3): a frame of the sweep drawn three levels darker all over
            data = bytes(level - 3 if index % 4 != 3 and level >= 3 else level for index, level in enumerate(data))
        if os.environ.get("CAR_PLAN_MUTATE") == "canvasink":
            # the mutation checks (ui3): the canvas three levels darker, and a still cut from it not
            data = bytes(level - 3 if index % 4 != 3 and level >= 3 else level for index, level in enumerate(data))
        if os.environ.get("CAR_PLAN_MUTATE") == "flat" and isinstance(drawn, dict) and drawn.get("card"):
            # the mutation checks: nothing drawn round the card (its lift lost) - every pixel outside it the corner's
            width = int(drawn["size"][0])
            left, top, right, bottom = (int(part) for part in drawn["card"])
            changed = bytearray(data)
            for index in range(0, len(changed), 4):
                x, y = (index // 4) % width, (index // 4) // width
                if not (left <= x < right and top <= y < bottom):
                    changed[index:index + 4] = data[0:4]
            data = bytes(changed)
        return data

    @property
    def width(self):
        return int(ask("renderer_canvas", renderer=self._owner.handle)[0])

    @property
    def height(self):
        return int(ask("renderer_canvas", renderer=self._owner.handle)[1])

    @property
    def smoothing(self):
        """The canvas's smoothing (seat ui2): SurfaceCanvas.Smoothing, which the C# renderer sets whenever its design or
        High Contrast is set (CornersFollowTheLook), in the look the test's renderer has now."""
        found = ask("renderer_smoothing", renderer=self._owner.handle, look=self._owner._look())
        if os.environ.get("CAR_PLAN_MUTATE") == "smoothing" and found is not None:
            found = 0.0 if found else 1.0           # the mutation checks: the other design's corners
        return found


class _HostFonts:
    """What a test reads of a renderer's fonts: the faces by role and the key (locale, scale) they were made for."""

    def __init__(self, found):
        self.key = (found["locale"], _number(found["scale"]))
        self.faces = dict(found["faces"])


class HostRenderer:
    """popup.Renderer as the C#'s SurfaceRenderer (src/gui/SurfaceRenderer.cs), kept in the plan probe: a test's
    `popup.Renderer()` is one of these under CODEX_AR_CORE=rust. Its look (theme, design, contrast, lone, sweep_ms) is
    the attributes the test sets, sent with every call; use, measure and lines are the C#'s fonts' (SurfaceText over
    GDI); layout is the C#'s own (Renderer.Layout) in the reference's container kinds; draw, draw_halo, draw_scene and
    canvas.pixels() are the C#'s drawing, read back as the C#'s bytes. Anything else a test reads of the Python
    renderer (its fonts' handles, its shadow images, its kept ground) is not here and raises: never answered by Python.
    The one exception is _rgb, a token's colour a test reads to make its own input: the shared tokens' (brand)."""

    module = None
    LOOK = ("theme", "design", "contrast", "lone", "sweep_ms")

    def __init__(self):
        found = ask("renderer_open")             # the C#'s own first look (S6.4f3), as the Python starts from its own
        if os.environ.get("CAR_PLAN_MUTATE") == "defaultdesign":
            found["design"] = "plain"
        self.handle = found["renderer"]
        self.theme, self.design, self.contrast, self.lone = found["theme"], found["design"], found["contrast"], found["lone"]
        self.sweep_ms = found["sweep_ms"]
        self.canvas = _HostCanvas(self)
        self._items = {}
        self._drawn = None

    def _look(self) -> dict:
        contrast = bool(self.contrast)
        if os.environ.get("CAR_PLAN_MUTATE") == "hcdrop" and self.design == "classic":
            contrast = False                     # the mutation checks: one design escaping High Contrast
        elif os.environ.get("CAR_PLAN_MUTATE") == "hcdropall":
            contrast = False                     # (ui3) every design escaping it
        sweep = None if self.sweep_ms is None or os.environ.get("CAR_PLAN_MUTATE") == "nosweep" else float(self.sweep_ms)
        look = {"theme": self.theme, "design": self.design, "contrast": contrast, "lone": bool(self.lone),
                "sweep_ms": sweep}           # (ui3) nosweep: the mutation checks' light drawn with no sweep
        system = self._system()
        if system is not None:
            look["system"] = system
        return look

    def _system(self):
        """The system colours a test pinned by patching the renderer module's system_rgb (test_surface_parity's
        SYSTEM, as its render jobs carry them), by name; None where it is the theme's own (Windows' colours)."""
        from codex_auto_resume.ui.popup import theme
        current = getattr(self.module, "system_rgb", theme.system_rgb)
        if current is theme.system_rgb:
            return None
        pinned = {}
        for name in theme.SYSTEM_COLOURS:
            try:
                pinned[name] = [int(level) for level in current(name)]
            except KeyError:
                continue                         # a name the test's stand-in does not answer: Windows' own
        return pinned

    def _letters(self, locale):
        from codex_auto_resume.ui.popup import fonts
        return fonts._letters(locale)

    @staticmethod
    def _stand_in():
        """The face the test stands in for Windows' UI font, which the C# takes as SurfaceFonts.Pinned: a picture's
        (fonts.windows_ui_face), or the answer of a message_face the test patched; None to let the C# ask Windows."""
        from codex_auto_resume.ui.popup import fonts
        if fonts._PINNED:
            return fonts._PINNED[-1]
        current = fonts.message_face
        return None if getattr(current, "rust_core", None) == "host" else current()

    def close(self):
        if self.handle is not None:
            ask("renderer_close", renderer=self.handle)
            self.handle, self.canvas = None, None

    def use(self, locale, scale):
        ask("renderer_use", renderer=self.handle, locale=locale, scale=float(scale), letters=self._letters(locale),
            pinned=self._stand_in(), look=self._look())

    def measure(self, role, text, width, wrap):
        return tuple(ask("renderer_measure", renderer=self.handle, role=role, text=text, width=int(width), wrap=bool(wrap)))

    def lines(self, role, text, width):
        return ask("renderer_lines", renderer=self.handle, role=role, text=text, width=int(width))

    @property
    def fonts(self):
        found = ask("renderer_fonts", renderer=self.handle)
        return None if found is None else _HostFonts(found)

    def layout(self, vm, scale, locale):
        found = ask("renderer_layout", renderer=self.handle, vm=wire(vm), scale=float(scale), locale=locale,
                    letters=self._letters(locale), pinned=self._stand_in(), look=self._look())
        module = self.module
        reference = module.plan(vm, scale, self.measure)       # the reference's container kinds, at the host's measures
        if module.l10n.right_to_left(locale):
            reference = module.mirror(reference)
        return self._hold(_kept(found, reference))

    def _hold(self, plan):
        """The plan, its items named so face_colours and _corner can tell the C# which item of which kept plan."""
        for index, item in enumerate(plan.get("items", ())):
            self._items[id(item)] = (plan, index)
        return plan

    def _item_of(self, item):
        plan, index = self._items.get(id(item), (None, None))
        if plan is None or plan["items"][index] is not item:
            raise TypeError("the host answers only for an item of a plan this renderer laid out")
        return plan, index

    def _corner(self, item, scale):
        """A laid-out item's corner (seat ui2): SurfaceRenderer.Corner on the item of the kept plan."""
        plan, index = self._item_of(item)
        found = ask("renderer_corner", renderer=self.handle, plan=handle_of(plan), index=index, scale=float(scale),
                    look=self._look())
        if os.environ.get("CAR_PLAN_MUTATE") == "corner_radius":
            found = float(found) + 3.0                # the mutation checks: a corner the drawing does not have
        return int(found) if float(found).is_integer() else found

    def _radii(self):
        """The design's corner radii by role (seat ui2): SurfaceRenderer.Radius for every role brand names."""
        from codex_auto_resume import brand
        roles = list(brand.design_radii(brand.DEFAULT_DESIGN))
        found = ask("renderer_radii", renderer=self.handle, roles=roles, look=self._look())
        return {role: int(found[role]) for role in roles}

    def _text(self, *unused):
        """The Python renderer's words. A test may stand a no-op in for it (patch.object(renderer, "_text", ...)): the host
        then draws the plan without its lines of text (S6.4f3); called itself, it is refused."""
        raise TypeError("the host draws its own words; a stand-in for _text draws the plan without them")

    def _words(self) -> bool:
        """False when the test stood a no-op in for _text: the C# draws the plan less its text items, which only its words
        and the card-alone seal read - so a renderer drawing the card alone (lone) is refused rather than answered."""
        if "_text" not in self.__dict__ or os.environ.get("CAR_PLAN_MUTATE") == "words":
            return True
        if self.lone:
            raise TypeError("the host draws without its words only a plan not drawn alone (the seal reads the words' boxes)")
        return False

    def draw(self, vm, plan, *, frame=None, hover=None, pressed=None, focus=None, glides=None, scene_ms=0.0, faces=None):
        self._drawn = plan
        self._halo_drawn = False
        if os.environ.get("CAR_PLAN_MUTATE") == "frozen":
            scene_ms = 0.0                       # the mutation checks: a scene that does not move
        ask("renderer_draw", renderer=self.handle, plan=plan_handle(plan), frame=_frame_wire(frame), hover=wire(hover),
            pressed=wire(pressed), focus=wire(focus),
            glides=[[wire(target), float(amount)] for target, amount in (glides or {}).items()], scene_ms=float(scene_ms),
            faces=[[wire(target), wire(fill), wire(edge), float(amount)]
                   for target, ((fill, edge), amount) in (faces or {}).items()], look=self._look(), words=self._words(),
            specks=_specks(plan, scene_ms))
        _tell_texts(self)
        return self.canvas

    def draw_halo(self, plan, frame, *, restore=True):
        self._halo_drawn = True                  # (ui3) for the mutation checks' halohole
        ask("renderer_draw_halo", renderer=self.handle, plan=plan_handle(plan), frame=_frame_wire(frame), restore=bool(restore),
            look=self._look())
        return self.canvas

    def draw_scene(self, plan, milliseconds):
        if os.environ.get("CAR_PLAN_MUTATE") == "scene_ms":
            milliseconds = float(milliseconds) + 40.0
        ask("renderer_draw_scene", renderer=self.handle, plan=plan_handle(plan), ms=float(milliseconds), look=self._look(),
            specks=_specks(plan, milliseconds))
        _tell_scene(self)
        return self.canvas

    # What a test reads of the Python renderer's own state, answered from the C#'s (S6.4f3): its shadow images and its kept
    # ground, by the reference's tuple keys rebuilt from the C#'s string keys (SurfaceRenderer.KeyOf).
    @property
    def _images(self) -> dict:
        found = ask("renderer_images", renderer=self.handle)
        return {_key_of(each["key"]): _host_image(each) for each in found}

    @property
    def _ground_key(self):
        found = ask("renderer_ground_key", renderer=self.handle)
        if found is None:
            return None
        key = list(_key_of(found))
        key[6] = _keys_of(key[6])           # the parts: one string of each part's key, as the C# joins them
        return tuple(key)

    def _image(self, mask, shadow):
        found = ask("renderer_image", renderer=self.handle, mask={name: wire(mask[name]) for name in
                                                                   ("key", "width", "height", "centre", "extent", "coverage")},
                    shadow=[float(shadow.dx), float(shadow.dy), float(shadow.blur), shadow.token, float(shadow.alpha),
                            bool(shadow.inset)], look=self._look())
        return _host_image(found)

    @property
    def halo_rows(self):
        found = ask("renderer_halo_rows", renderer=self.handle)
        if os.environ.get("CAR_PLAN_MUTATE") == "halorows" and found is not None:
            found = [found[0] + 2, found[1] - 2]          # the mutation checks (ui2): a band narrower than the one redrawn
        return None if found is None else tuple(found)

    def _rgb(self, token) -> tuple:
        """A token's colour in this look, as popup.Renderer._rgb gives it: High Contrast's system colour (the host's
        contrast_colour), else brand's palette for the theme and design (light and Soft for anything unknown). A test
        reads it to make its own input - test_surface_parity's faces handed to draw - so it is the shared tokens',
        never a drawn answer."""
        from codex_auto_resume import brand
        from codex_auto_resume.ui.popup import theme
        if self.contrast:     # the renderer module's names, as the reference's _rgb reads them (a test may patch them)
            system_rgb = getattr(self.module, "system_rgb", theme.system_rgb)
            return system_rgb(getattr(self.module, "contrast_colour", theme.contrast_colour)(token))
        name = self.theme if self.theme in brand.THEMES else "light"
        design = self.design if self.design in brand.DESIGNS else brand.DEFAULT_DESIGN
        return brand.rgb(brand.palette(name, design)[token])

    def face_colours(self, item, state) -> tuple:
        plan, index = self._items.get(id(item), (None, None))
        if plan is None or plan["items"][index] is not item:
            raise TypeError("the host tells the faces only of an item of a plan this renderer laid out")
        fill, edge = ask("renderer_face_colours", renderer=self.handle, plan=handle_of(plan), index=index, state=state,
                         look=self._look())
        return tuple(fill), tuple(edge)

    def card_still(self, plan, pad=None) -> tuple:
        found = ask("renderer_card_still", renderer=self.handle, plan=plan_handle(plan), pad=None if pad is None else int(pad),
                    look=self._look())
        picture = _picture(found)
        rule = os.environ.get("CAR_PLAN_MUTATE")
        width, height = int(found["width"]), int(found["height"])
        if rule == "stillink":
            # the mutation checks (ui3): the still's card three levels darker, and the canvas it was cut from not
            picture = bytes(level - 3 if index % 4 != 3 and level >= 3 else level for index, level in enumerate(picture))
        elif rule == "stilllight":
            # (ui3) every part-clear pixel of the still as light as its alpha lets it be: a pale halo round the card
            changed = bytearray(picture)
            for index in range(3, len(changed), 4):
                if 0 < changed[index] < 255:
                    changed[index - 3:index] = bytes((changed[index],) * 3)
            picture = bytes(changed)
        elif rule == "stillsize" and self.theme == "dark":
            width += 1                               # (ui3) a dark still a pixel wider than a light one
        return width, height, picture


def _host_renderer(module):
    """A test's `popup.Renderer()` (the class itself, not a subclass such as the icon's TipRenderer) is a HostRenderer;
    the product's own callers, and every subclass, keep Python's."""
    renderer = module.Renderer
    host = type("Renderer", (HostRenderer,), {"module": module, "__doc__": renderer.__doc__})

    def __new__(cls, *args, **kwargs):
        if cls is renderer and _test_frame(2) is not None:
            return host()
        return object.__new__(cls)

    renderer.__new__ = staticmethod(__new__)
    renderer.rust_core = "host"


def _layers(module):
    """layers.card_still(renderer, plan, pad) of a host renderer: the C#'s SurfaceLayers.CardStill on its kept plan. A
    Python renderer the product made keeps Python's."""
    original = module.card_still

    def card_still(renderer, plan, pad=None):
        if isinstance(renderer, HostRenderer):
            return renderer.card_still(plan, pad)
        return original(renderer, plan, pad)

    card_still.rust_core, card_still.__wrapped__, card_still.__doc__ = "host", original, original.__doc__
    module.card_still = card_still


def _corners(module):
    """notice_card.corner_coverage(radius, smoothing): the C#'s CardCorner.Coverage, rows of bytes; each (radius,
    smoothing)'s rows one Python object kept in the module's own _CORNERS under ("host", ...), so `is` holds where the
    C# keeps one answer."""
    def corner_coverage(original):
        def corner_coverage(radius, smoothing=None):
            key = ("host", radius, smoothing)
            kept = module._CORNERS.get(key)
            if kept is None:
                # Seat core5: a radius JSON cannot carry goes as repr's word, and the C#'s refusal of it is the
                # reference's ValueError (NaN) or OverflowError (an infinity), as test_surface_parity's corner edges ask.
                number = float(radius)
                try:
                    found = ask("corner_coverage", radius=number if math.isfinite(number) else repr(number),
                                smoothing=None if smoothing is None else float(smoothing))
                except HostRefused as refused:
                    kind = {"ArgumentException": ValueError, "OverflowException": OverflowError}.get(refused.kind)
                    if kind is None:
                        raise
                    raise kind(str(refused)) from None
                kept = tuple(bytes(row) for row in found)
                module._CORNERS[key] = kept
            return kept
        return corner_coverage
    _replace(module, "corner_coverage", corner_coverage)


_popup_renderer = MODULES["codex_auto_resume.ui.popup.renderer"]
MODULES["codex_auto_resume.ui.popup.renderer"] = lambda module: (_popup_renderer(module), _host_renderer(module))
MODULES["codex_auto_resume.ui.popup.layers"] = _layers
_card_and_corners = MODULES["codex_auto_resume.notice_card"]
MODULES["codex_auto_resume.notice_card"] = lambda module: (_card_and_corners(module), _corners(module))


# ------------------------------------------------------------------------------------------- the icon's raster frames
class _HostIconFrames:
    """tray.IconFrames as the C#'s IconFrames (src/gui/TrayMotion.cs), kept in the plan probe: `ground`, the head positions'
    `heads` (the C#'s own table) and `compose`, every frame the C#'s bytes. A frame the C# answers from its store is the
    same Python object as the last time (`is` holds where the C# kept one array); `_cache` is those frames by key, as many
    as the C# keeps. A size of nothing or a fine of less than one is the C#'s ArgumentException, raised as Python's
    ValueError; a look it does not know its KeyNotFoundException, as KeyError."""

    def __init__(self, size, fine=1, look=None):
        self.size, self.fine, self.look = int(size), int(fine), look
        try:
            found = ask("icon_frames_new", size=self.size, fine=self.fine, look=look)
        except HostRefused as refused:
            if os.environ.get("CAR_PLAN_MUTATE") == "refuse":
                raise RuntimeError(str(refused)) from None
            kind = {"ArgumentException": ValueError, "KeyNotFoundException": KeyError}.get(refused.kind, RuntimeError)
            raise kind(str(refused)) from None
        self.handle, self.ground, self.budget = found["frames"], bytes(found["ground"]), found["budget"]
        rule = os.environ.get("CAR_PLAN_MUTATE")
        if rule == "budget":
            self.budget = 1e12
        elif rule == "raster":
            self.ground = bytes(level - 3 if index % 4 != 3 and level >= 3 else level for index, level in enumerate(self.ground))
        elif rule == "lookbody" and look is not None:
            # a day's body drawn upside down: the ground's rows in the other order
            row = 4 * self.size
            self.ground = b"".join(self.ground[start:start + row] for start in range(len(self.ground) - row, -1, -row))
        elif rule == "lookring" and look is not None:
            # a day's body over the ring: the ground's lowest third forty levels darker
            row = 4 * self.size
            self.ground = bytes(max(0, level - 40) if index % 4 != 3 and index // row >= self.size * 0.7 else level
                                for index, level in enumerate(self.ground))
        elif rule == "flicker":
            # seat ui4: a host whose raster is not the same from one making to the next (every second frames made has
            # its first pixel one level lighter), the one defect an ordinary icon's two makings can show
            _HostIconFrames.made += 1
            if _HostIconFrames.made % 2 == 0:
                self.ground = bytes([min(255, self.ground[0] + 1)]) + self.ground[1:]
        elif rule == "budgetzero":
            self.budget = -1.0                      # seat ui4: a host's budget below anything a build costs
        self._count, self._heads, self._cache = int(found["count"]), None, {}

    made = 0

    @property
    def heads(self):
        if self._heads is None:
            self._heads = [(tuple(box), [[tuple(sample) for sample in row] for row in rows])
                           for box, rows in ask("icon_frames_heads", frames=self.handle)]
        return self._heads

    @property
    def _mark(self):
        """The pixels a day's mark covers, {(x, y): (hits, red, green, blue)}: the C#'s own table."""
        return {(x, y): (hits, red, green, blue)
                for x, y, hits, red, green, blue in ask("icon_frames_mark", frames=self.handle)}

    def compose(self, position, head) -> bytes:
        key = (int(position) % self._count, tuple(head))
        rule = os.environ.get("CAR_PLAN_MUTATE")
        if rule == "composefail":
            raise HostRefused("icon_frames_compose", "seat ui4: the host's frame refused")
        found = ask("icon_frames_compose", frames=self.handle, position=int(position) + (1 if rule == "turnpos" else 0),
                    head=[int(part) for part in head])
        if rule == "kept":
            found["kept"] = False
        if found["kept"] and key in self._cache:
            return self._cache[key]
        frame = bytes(found["pixels"])
        if rule == "raster":
            frame = bytes(level - 3 if index % 4 != 3 and level >= 3 else level for index, level in enumerate(frame))
        self._cache.pop(key, None)
        if len(self._cache) >= 256:                     # TrayMotion.Cache: the C# store's own bound
            self._cache.pop(next(iter(self._cache)))
        self._cache[key] = frame
        return frame


def _raster(module):
    """IconFrames and build_icon_frames of a test's own call: the C#'s frames; the budget check is the host's
    (TrayIcon's: the clock read round the build, over TrayMotion.BuildBudgetMs, then no frames)."""
    original = module.IconFrames

    class IconFrames:
        """A test's IconFrames is the host's; the product's own callers keep Python's."""

        def __new__(cls, *args, **kwargs):
            if _test_frame(2) is None:
                return original(*args, **kwargs)
            return _HostIconFrames(*args, **kwargs)

    IconFrames.__wrapped__, IconFrames.rust_core = original, "host"
    module.IconFrames = IconFrames

    def build(original_build):
        def build_icon_frames(size, clock=module.time.perf_counter, fine=1, look=None):
            started = clock()
            frames = _HostIconFrames(size, fine, look)
            if (clock() - started) * 1000.0 > frames.budget:
                return None
            return frames
        return build_icon_frames
    _replace(module, "build_icon_frames", build)


# ------------------------------------------------------------------------------------------- the type
def _fonts_faces(module):
    """font_faces, font_candidates and message_face (src/gui/SurfaceFonts.cs FontFaces, FontCandidates, UiFace): Windows'
    UI font is asked of the C# unless the test stands in its answer (`system`, or a message_face it patched), and a
    `lacks` the test hands in is asked back."""
    def windows_face():
        current = module.message_face
        return ask("message_face") if getattr(current, "rust_core", None) == "host" else current()

    def common(locale, system, lacks):
        fields = {"locale": locale, "system": windows_face() if system is module._ASK_WINDOWS else _scalar(system),
                  "letters": module._letters(locale) if isinstance(locale, str) else None, "lacks": lacks is not None}
        if lacks is not None:
            def answer(face, text):
                found = lacks(face, text)
                return found if isinstance(found, str) else ("\u0001" if found else "")
            fields["_callbacks"] = {"lacks": answer}
        return fields

    def faces(original):
        def font_faces(locale, system=module._ASK_WINDOWS, lacks=None):
            return tuple(ask("font_faces", **common(locale, system, lacks)))
        return font_faces

    def candidates(original):
        def font_candidates(locale, weight, system=module._ASK_WINDOWS, lacks=None):
            return tuple((face, int(weight_of)) for face, weight_of in
                         ask("font_candidates", weight=int(weight), **common(locale, system, lacks)))
        return font_candidates

    def message(original):
        def message_face():
            return ask("message_face")
        return message_face

    for name, make in (("font_faces", faces), ("font_candidates", candidates), ("message_face", message)):
        _replace(module, name, make)


def _theme_readers(module):
    """The theme's choices (src/gui/SurfaceTheme.cs): theme_choice, effective_theme, appearance, design_choice."""
    def light(value):
        return value if isinstance(value, bool) else None

    def one(op):
        def make(original):
            def proxy(value):
                return ask(op, value=_scalar(value))
            return proxy
        return make

    def effective(original):
        def effective_theme(choice, apps_use_light=None):
            return ask("effective_theme", choice=_scalar(choice), light=light(apps_use_light))
        return effective_theme

    def appearance(original):
        def appearance(choice, apps_use_light=None, contrast=False):
            return ask("appearance", choice=_scalar(choice), light=light(apps_use_light), contrast=bool(contrast))
        return appearance

    def setter(op):
        def make(original):
            def proxy(value):
                ask(op, value=_scalar(value))
            return proxy
        return make

    def getter(op):
        def make(original):
            def proxy():
                return ask(op)
            return proxy
        return make

    def adopt(original):
        def adopt_settings(values):
            ask("adopt_settings", values={str(key): _scalar(value) for key, value in values.items()}
                if isinstance(values, dict) else None)
        return adopt_settings

    for name, make in (("theme_choice", one("theme_choice")), ("design_choice", one("design_choice")),
                       ("effective_theme", effective), ("appearance", appearance)):
        _replace(module, name, make)
    # Not routed: set_reduce_motion, set_theme, set_design, theme_setting, design_setting, adopt_settings, reduced_motion.
    # They are one state the product's own callers set (the watcher adopting its settings) and a test then reads: the
    # C#'s copy in the probe would be a second state the product never sets (the shim's sweep showed it: test_tray_cards
    # and test_tray_icon_motion read 'system' where the watcher had adopted 'dark'). Their ops stay in PlanProbe.cs for a
    # twin that sets and reads the C#'s state alone.
    del setter, getter, adopt


_tray_motion_first = MODULES["codex_auto_resume.ui.tray.motion"]
MODULES["codex_auto_resume.ui.tray.motion"] = lambda module: (_tray_motion_first(module), _raster(module))
_role_sizes = MODULES["codex_auto_resume.ui.popup.fonts"]
MODULES["codex_auto_resume.ui.popup.fonts"] = lambda module: (_role_sizes(module), _fonts_faces(module))
_contrast_colours = MODULES["codex_auto_resume.ui.popup.theme"]
MODULES["codex_auto_resume.ui.popup.theme"] = lambda module: (_contrast_colours(module), _theme_readers(module))


# ------------------------------------------------------------------------------------------- S6.4f3
def plan_handle(plan):
    """The probe's handle of the plan a renderer call names: the host's own plan as it laid it out, or - a dict the test
    built itself, or a host plan it changed after - the C#'s SurfacePlan of the same fields (PlanProbe `plan_from_dict`).
    Anything that is not a plan is refused."""
    if isinstance(plan, HostPlan) and _seal(plan) == plan.sealed:
        return plan.handle
    if not isinstance(plan, dict):
        raise TypeError("the host draws a plan (a dict), not a %s" % type(plan).__name__)
    sent = wire(plan)
    if os.environ.get("CAR_PLAN_MUTATE") == "dictplan" and sent.get("items"):
        sent["items"] = sent["items"][:-1]
    return ask("plan_from_dict", plan=sent)


def _specks(plan, milliseconds):
    """How the test stood brand.speck_frame in, for the host to draw the same (PlanProbe WithSpecks): None while it is the
    product's own; "none" when the stand-in answers no speck for any band; "unculled" when it answers every speck whatever
    band is asked (the product's culling taken away). Any other stand-in is refused: the C# draws its own specks, and only
    these two can be stood in there (by its own tables). The C# keeps its culling by height (out of the band's top and
    foot, where the band's clip shows nothing of a speck either)."""
    from codex_auto_resume import brand
    from codex_auto_resume.brand import days
    current = brand.speck_frame
    looks = sorted({item["scene"] for item in plan.get("items", ()) if item.get("kind") == "scene" and item.get("scene")}) \
        if isinstance(plan, dict) else []
    if os.environ.get("CAR_PLAN_MUTATE") == "scenegone" and looks:
        return "scenegone"                       # the mutation checks: a look whose scene the host cannot draw
    if current is days.speck_frame or not looks or os.environ.get("CAR_PLAN_MUTATE") == "specks":
        return None
    modes = set()
    for look in looks:
        every = days.speck_frame(look, milliseconds)
        none = current(look, milliseconds) == [] and current(look, milliseconds, (0.0, days.SPECK_BAND)) == []
        unculled = (bool(every) and current(look, milliseconds, (0.0, 0.0)) == every
                    and current(look, milliseconds, (days.SPECK_BAND, days.SPECK_BAND)) == every)
        modes.add("none" if none and every else "unculled" if unculled else None)
    if len(modes) != 1 or None in modes:
        raise TypeError("the host draws its own specks; brand.speck_frame may be stood in only by one answering none or "
                        "every speck")
    return modes.pop()


_NUMBER = []


def _parse_key(text, at):
    """One value of SurfaceRenderer.KeyOf's form ("~", "T", "F", "s<length>:<text>", "n<number>", "t<name>[<key>]",
    "[<value>,...]") from `at`: (the value, where it ends). Lists as tuples, as the reference's keys hold them."""
    if not _NUMBER:
        import re
        _NUMBER.append(re.compile(r"-?(?:Infinity|NaN|[0-9.]+(?:E[-+]?[0-9]+)?)"))
    head = text[at]
    if head == "~":
        return None, at + 1
    if head in "TF":
        return head == "T", at + 1
    if head == "s":
        colon = text.index(":", at)
        length = int(text[at + 1:colon])
        return text[colon + 1:colon + 1 + length], colon + 1 + length
    if head == "n":
        found = _NUMBER[0].match(text, at + 1)
        number = found.group(0)
        return (float(number) if any(mark in number for mark in ".EIN") else int(number)), found.end()
    if head == "t":
        name, at = _parse_key(text, at + 1)
        if at < len(text) and text[at] not in ",]":
            key, at = _parse_key(text, at)
            return (name, key), at
        return (name,), at
    if head == "[":
        items, at = [], at + 1
        while text[at] != "]":
            value, at = _parse_key(text, at)
            if text[at] != ",":
                raise ValueError("a key list's item ends at ',': %r" % text[at:at + 20])
            items.append(value)
            at += 1
        return tuple(items), at + 1
    raise ValueError("no key value at %r" % text[at:at + 20])


def _key_of(text):
    value, end = _parse_key(text, 0)
    if end != len(text):
        raise ValueError("a key has more after its value: %r" % text[end:end + 20])
    rule = os.environ.get("CAR_PLAN_MUTATE")
    if rule == "imagekey" and isinstance(value, tuple) and len(value) == 5:
        value = (value[0], {"light": "dark"}.get(value[1], "light"), {"soft": "plain"}.get(value[2], "soft")) + value[3:]
    elif rule == "groundkey" and isinstance(value, tuple) and len(value) == 8:
        value = value[:2] + ({"light": "dark"}.get(value[2], "light"), {"soft": "plain"}.get(value[3], "soft")) + value[4:]
    return value


def _keys_of(text):
    """Keys one after another in one string (the ground key's parts, as the C# joins them): a tuple of them."""
    found, at = [], 0
    while at < len(text):
        value, at = _parse_key(text, at)
        found.append(value)
    return tuple(found)


class _HostImage:
    """One of the C# renderer's kept shadow images (SurfaceShadowImage): its size, and its premultiplied BGRA pixels read
    when asked. The same C# image is the same object here (`is` holds where the C# kept one image)."""

    def __init__(self, found):
        self.handle, self.width, self.height = found["image"], int(found["width"]), int(found["height"])
        self._data = None

    @property
    def _pixels(self) -> bytearray:
        if self._data is None:
            self._data = bytearray(_picture(ask("image_pixels", image=self.handle)))
        return self._data


_HOST_IMAGES: dict = {}


def _host_image(found):
    if os.environ.get("CAR_PLAN_MUTATE") == "imagesame":
        return _HostImage(found)
    image = _HOST_IMAGES.get(found["image"])
    if image is None:
        image = _HOST_IMAGES[found["image"]] = _HostImage(found)
    return image


_LEAKED = [0]


def _gdiplus(module):
    """gdiplus_objects() of a test's own call: the Python's own count and the C# surfaces' (SurfaceGdip.GdipObjects) in
    the plan probe, which holds every host renderer's images, graphics, brushes, pens and paths."""
    def objects(original):
        def gdiplus_objects():
            found = int(ask("gdiplus_objects"))
            if os.environ.get("CAR_PLAN_MUTATE") == "leak":
                _LEAKED[0] += 1
                found += _LEAKED[0]
            return original() + found
        return gdiplus_objects
    _replace(module, "gdiplus_objects", objects)


MODULES["codex_auto_resume.ui.popup.gdiplus"] = _gdiplus


# ------------------------------------------------------------------------------------------- the shadow window's layers
class _HostLayerPicture:
    """The shadow window's picture of a host CardLayers (its SurfaceCanvas): pixels, size, close."""

    def __init__(self, layers):
        self._layers = layers

    def pixels(self) -> bytes:
        return _picture(ask("layers_pixels", layers=self._layers.handle))

    @property
    def width(self):
        return int(ask("layers_canvas", layers=self._layers.handle)[0])

    @property
    def height(self):
        return int(ask("layers_canvas", layers=self._layers.handle)[1])

    def close(self):
        if self._layers.handle is not None:
            ask("layers_close", layers=self._layers.handle)
            self._layers.handle = None


class _HostLayerImages:
    """How many shadow images a host CardLayers keeps (its Images)."""

    def __init__(self, layers):
        self._layers = layers

    def __len__(self):
        found = int(ask("layers_images", layers=self._layers.handle))
        return found + 1 if os.environ.get("CAR_PLAN_MUTATE") == "layerimages" else found

    def __bool__(self):
        return len(self) > 0


class _HostLayers:
    def __init__(self):
        self.handle = ask("layers_open")
        self.picture, self.images = _HostLayerPicture(self), _HostLayerImages(self)


def _card_layers(module):
    """CardLayers.shade(renderer, plan) with a host renderer: the C#'s CardLayers.Shade (src/gui/SurfaceLayers.cs) in the plan
    probe, a shadow window of no window; the layers' picture, margin, shadows and images are then the C#'s. A Python
    renderer (the product's own window) keeps Python's."""
    cls = module.CardLayers
    shade_first, drop_first = cls.shade, cls._drop_images

    def shade(self, renderer, plan):
        if not isinstance(renderer, HostRenderer):
            return shade_first(self, renderer, plan)
        host = self.__dict__.get("_host_layers")
        if host is None:
            host = _HostLayers()
            self.picture.close()
            self._host_layers, self.picture, self.images = host, host.picture, host.images
        found = ask("layers_shade", layers=host.handle, renderer=renderer.handle, plan=plan_handle(plan),
                    look=renderer._look())
        self.margin = int(found["margin"])
        self.shadows = tuple(module.FloatShadow(*each) for each in found["shadows"])
        return bool(found["changed"])

    def _drop_images(self):
        host = self.__dict__.get("_host_layers")
        if host is None:
            return drop_first(self)
        if host.handle is not None:
            ask("layers_drop_images", layers=host.handle)
        return None

    for name, proxy, first in (("shade", shade, shade_first), ("_drop_images", _drop_images, drop_first)):
        proxy.rust_core, proxy.__wrapped__, proxy.__doc__ = "host", first, first.__doc__
        setattr(cls, name, proxy)


_layers_first = MODULES["codex_auto_resume.ui.popup.layers"]
MODULES["codex_auto_resume.ui.popup.layers"] = lambda module: (_layers_first(module), _card_layers(module))


# ------------------------------------------------------------------------------------------- the icon's card
class HostTipRenderer(HostRenderer):
    """tipcard.TipRenderer as the C#'s SurfaceRenderer drawing the icon's card (src/gui/SurfaceDrawn.cs TipLayout, DrawTip,
    DrawTipLight; the fonts' metrics and ink are its GDI's): tip_layout, metrics, ink, draw_tip and draw_tip_light, with
    everything HostRenderer answers. A light drawn alone before its card is the C#'s ArgumentException, raised as Python's
    ValueError."""

    tipcard = None

    def tip_layout(self, parts, light, scale, locale, day=None):
        found = ask("renderer_tip_layout", renderer=self.handle, parts=wire(parts), light=light, scale=float(scale),
                    locale=locale, day=day, letters=self._letters(locale), pinned=self._stand_in(), look=self._look())
        tipcard = self.tipcard
        mirrored = tipcard.l10n.right_to_left(locale)

        def ink(role, text):
            first, last = self.ink(role, text)
            return (last, first) if mirrored else (first, last)
        # the reference's container kinds, at the host's own measures, metrics and ink
        reference = tipcard.tip_layout(parts, light, scale, self.measure, self.metrics, day, ink)
        return self._hold(_kept(found, tipcard.popup.mirror(reference) if mirrored else reference))

    def metrics(self, role):
        return tuple(float(each) for each in ask("renderer_metrics", renderer=self.handle, role=role))

    def ink(self, role, text):
        return tuple(int(each) for each in ask("renderer_ink", renderer=self.handle, role=role, text=text))

    def draw_tip(self, plan, frame=None):
        if os.environ.get("CAR_PLAN_MUTATE") == "slowdraw":
            import time
            time.sleep(0.035)                             # the mutation checks (ui2): a draw slower than the card's budget
        ask("renderer_draw_tip", renderer=self.handle, plan=plan_handle(plan), frame=_frame_wire(frame), look=self._look(),
            specks=_specks(plan, 0.0))
        return self.canvas

    def draw_tip_light(self, plan, frame, *, restore=True):
        try:
            ask("renderer_draw_tip_light", renderer=self.handle, plan=plan_handle(plan), frame=_frame_wire(frame),
                restore=bool(restore), look=self._look())
        except HostRefused as refused:
            if refused.kind == "ArgumentException":
                raise ValueError(str(refused)) from None
            raise
        return self.canvas


def host_tip_renderer(tipcard):
    """A HostTipRenderer for the tipcard module given (a twin hands it in where the product makes its TipRenderer)."""
    host = type("TipRenderer", (HostTipRenderer,), {"tipcard": tipcard, "module": sys.modules[tipcard.popup.__name__ + ".renderer"],
                                                     "__doc__": HostTipRenderer.__doc__})
    return host()


def host_tip_place(plan, work, monitor, box) -> tuple:
    """tipcard.tip_place as the C#'s TipCard.TipPlace on the plan the probe holds."""
    found = ask("tip_place", plan=plan_handle(plan), work=wire(work), monitor=wire(monitor), box=wire(box))
    if os.environ.get("CAR_PLAN_MUTATE") == "tipplace":
        found = [found[0], found[1] + 1]
    return tuple(found)


def _tipcard(module):
    """A test's own tipcard.draw_offscreen and tip_place: the host's (HostTipRenderer, TipCard.TipPlace, TipDay)."""
    def offscreen(original):
        import inspect
        signature = inspect.signature(original)

        def draw_offscreen(*args, **kwargs):
            bound = signature.bind(*args, **kwargs)
            bound.apply_defaults()
            given = bound.arguments
            renderer = host_tip_renderer(module)
            try:
                renderer.theme, renderer.design, renderer.contrast = given["theme"], given["design"], given["contrast"]
                day = ask("tip_day", look=given["day"], contrast=bool(given["contrast"]), design=given["design"])
                if os.environ.get("CAR_PLAN_MUTATE") == "tipday":
                    day = given["day"]                    # the mutation checks (ui2): the day whatever the look
                plan = renderer.tip_layout(given["parts"], given["light"], given["scale"], given["locale"], day)
                return plan, bytes(renderer.draw_tip(plan, given["frame"]).pixels())
            finally:
                renderer.close()
        return draw_offscreen

    def place(original):
        return host_tip_place

    _replace(module, "draw_offscreen", offscreen)
    _replace(module, "tip_place", place)


MODULES["codex_auto_resume.ui.tray.tipcard"] = _tipcard


# ------------------------------------------------------------------------------------------- seat ui2 (2026-11-29)
# What a test stands in for under the host's drawing, told from S6.3e's seams (src/gui/SurfaceRenderer.cs TextDrawn, ScenePieces,
# SceneBrushes): the C# draws, and the test's own stand-in is then called once for each line, piece or brush the C# drew,
# so the test's assertions run on the C#'s own record. The menu and the icon's card a test makes itself are the C#'s.
_ORIGINALS: dict = {}


class _Nothing:
    """A painter, a GDI+ table, anything a stood-in piece or brush is handed so the test's stand-in can call through to the
    Python it wraps without drawing: every attribute is itself, every call answers 0."""

    def __call__(self, *unused, **also):
        return 0

    def __getattr__(self, name):
        return self


def _drawtext_stand_in():
    """The test's stand-in for user32.DrawTextW (patch.object on the popup's user32), or None while it is Windows' own."""
    import ctypes
    from codex_auto_resume.ui.popup import win32
    current = getattr(win32._dll("user32"), "DrawTextW")
    return None if isinstance(current, ctypes._CFuncPtr) else current


def _tell_texts(renderer):
    """Each line the C#'s last draw handed DrawTextW, with its flags (TextDrawn), told to the test's stand-in as the
    Python's _text would call it: (dc, text, -1, rect, flags) - no device context and no rectangle, so the Windows call
    the stand-in may make through draws nothing."""
    stand_in = _drawtext_stand_in()
    if stand_in is None:
        return
    told = ask("renderer_texts_drawn", renderer=renderer.handle)
    rule = os.environ.get("CAR_PLAN_MUTATE")
    if rule == "textdrop" and told:
        told = told[:-1]                            # the mutation checks: a line not drawn
    from codex_auto_resume.ui.popup import win32
    for text, flags in told:
        flags = int(flags)
        if rule == "rtlflags":
            flags &= ~win32.DT_RTLREADING           # the mutation checks: nothing read right to left
        elif rule == "rightflags":
            flags &= ~win32.DT_RIGHT                # the mutation checks: nothing aligned right
        stand_in(None, text, -1, None, flags)


def _tell_scene(renderer):
    """The pieces and the brushes the C#'s last scene used (ScenePieces, SceneBrushes), told to the test's stand-ins for
    Renderer._scene_shape and _Painter._brush when it stood them in: one call a piece (a no-op glow on a painter that draws
    nothing), one call a brush made outside a rounded fill (its colour)."""
    from codex_auto_resume.ui.popup import gdiplus
    shape_in = renderer.module.Renderer.__dict__.get("_scene_shape") is not _ORIGINALS.get("scene_shape")
    brush_in = gdiplus._Painter.__dict__.get("_brush") is not _ORIGINALS.get("brush")
    if not (shape_in or brush_in):
        return
    cost = ask("renderer_scene_cost", renderer=renderer.handle)
    pieces, brushes = int(cost["pieces"]), [int(colour) for colour in cost["brushes"]]
    rule = os.environ.get("CAR_PLAN_MUTATE")
    if rule == "everyspeck":
        pieces += 100000                            # the mutation checks: every speck of every band filled
    elif rule == "brushagain" and brushes:
        brushes.append(brushes[0])                  # the mutation checks: a colour's brush made twice
    if shape_in:
        shape = renderer.module.Renderer._scene_shape
        for _ in range(pieces):
            shape(_Nothing(), ("glow", (0.0, 0.0, 0.0, 1.0), "#000000", 0.0), lambda point: point, 1.0)
    if brush_in:
        made = gdiplus._Painter._brush
        for colour in brushes:
            made(_Nothing(), colour)


class HostMenuRenderer(HostRenderer):
    """menuwindow.MenuRenderer as the C#'s SurfaceRenderer drawing the icon's menu (src/gui/SurfaceDrawn.cs MenuLayout,
    DrawMenu): a test's own MenuRenderer() under CODEX_AR_CORE=rust; the product's menu window keeps Python's."""

    menuwindow = None

    def menu_layout(self, entries, scale, locale, max_width=None):
        found = ask("renderer_menu_layout", renderer=self.handle, entries=wire(entries), scale=float(scale), locale=locale,
                    max_width=None if max_width is None else int(max_width), letters=self._letters(locale),
                    pinned=self._stand_in(), look=self._look())
        menuwindow = self.menuwindow
        reference = menuwindow.menu_layout(entries, scale, self.measure, max_width)     # the containers' kinds only
        if menuwindow.l10n.right_to_left(locale):
            reference = menuwindow.menu_mirror(reference)
        return self._hold(_kept(found, reference))

    def draw_menu(self, plan, selected=None):
        ask("renderer_draw_menu", renderer=self.handle, plan=plan_handle(plan),
            selected=None if selected is None else int(selected), look=self._look())
        return self.canvas


def _lift_refused(self, *unused, **also):
    raise TypeError("the host draws its own lifts and inset lights; the Python's _lift and _inner are not called")


# The icon's card a test makes itself: the C# draws it, so the Python's own lift and inset light are never called (a test
# that wraps them sees no call; what it reads of the pixels is the C#'s).
HostTipRenderer._lift = _lift_refused
HostTipRenderer._inner = _lift_refused


def _made_by_a_test(owner, make):
    """`owner()` called by a test module is `make()`; every other caller (the product's windows, a subclass) Python's."""
    def __new__(cls, *args, **kwargs):
        if cls is owner and _test_frame(2) is not None:
            return make()
        return object.__new__(cls)

    owner.__new__ = staticmethod(__new__)
    owner.rust_core = "host"


def _menuwindow(module):
    popup_renderer = sys.modules["codex_auto_resume.ui.popup.renderer"]
    host = type("MenuRenderer", (HostMenuRenderer,), {"menuwindow": module, "module": popup_renderer,
                                                      "__doc__": HostMenuRenderer.__doc__})
    _made_by_a_test(module.MenuRenderer, host)


def _test_tips(module):
    _made_by_a_test(module.TipRenderer, lambda: host_tip_renderer(module))


def _scene_originals(module):
    _ORIGINALS["scene_shape"] = module.Renderer.__dict__.get("_scene_shape")


def _brush_original(module):
    _ORIGINALS["brush"] = module._Painter.__dict__.get("_brush")


MODULES["codex_auto_resume.ui.popup.menuwindow"] = _menuwindow
_tips_first = MODULES["codex_auto_resume.ui.tray.tipcard"]
MODULES["codex_auto_resume.ui.tray.tipcard"] = lambda module: (_tips_first(module), _test_tips(module))
_renderer_first = MODULES["codex_auto_resume.ui.popup.renderer"]
MODULES["codex_auto_resume.ui.popup.renderer"] = lambda module: (_scene_originals(module), _renderer_first(module))
_gdiplus_first = MODULES["codex_auto_resume.ui.popup.gdiplus"]
MODULES["codex_auto_resume.ui.popup.gdiplus"] = lambda module: (_brush_original(module), _gdiplus_first(module))


def _tipplan(module):
    """tipplan.tip_layout(parts, light, scale, measure, metrics, day, ink) of a test's own: the reference's call made once
    with its measure, metrics and ink recorded, and TipPlan.Layout (src/gui/TipPlan.cs) laying the card out from those tables
    alone (tip_layout_kept); the C#'s plan in the reference's container kinds."""
    def tip_layout(original):
        def layout(parts, light, scale, measure, metrics=None, day=None, ink=None):
            table, metric_table, ink_table = {}, {}, {}

            def measured(role, text, at, wrap):
                found = measure(role, text, at, wrap)
                table[(role, text if text else " ", max(1, int(at)), _flags(wrap))] = (int(found[0]), int(found[1]))
                return found

            def metric(role):
                found = metrics(role)
                metric_table[role] = [float(found[0]), float(found[1])]
                return found

            def inked(role, text):
                found = ink(role, text)
                ink_table[(role, text)] = [int(found[0]), int(found[1])]
                return found
            reference = original(parts, light, scale, measured, metric if metrics else None, day, inked if ink else None)
            found = ask("tip_layout_kept", parts=wire(parts), light=light, scale=float(scale), day=day,
                        measure=[[role, text, at, flags, w, h] for (role, text, at, flags), (w, h) in table.items()],
                        metrics=metric_table if metrics else None,
                        ink=[[role, text, first, last] for (role, text), (first, last) in ink_table.items()] if ink else None)
            return _kept(found, reference)
        return layout

    def tip_anchor(original):
        def anchor(icon=None, point=None, cursor=None):
            found = ask("tip_anchor", icon=wire(icon), point=wire(point), cursor=wire(cursor))
            if os.environ.get("CAR_PLAN_MUTATE") == "anchor" and found is not None and cursor:
                found = [cursor[0], cursor[1], cursor[0] + 1, cursor[1] + 1]    # the mutation checks: the pointer first
            return None if found is None else tuple(found)
        return anchor

    _replace(module, "tip_layout", tip_layout)
    _replace(module, "tip_anchor", tip_anchor)


MODULES["codex_auto_resume.ui.tray.tipplan"] = _tipplan


def _menuplan(module):
    """The icon's menu's plan of a test's own (src/gui/MenuPlan.cs): menu_layout from the measure table the reference's call
    asked (menu_layout_kept), menu_mirror of a plan the host holds (or of the test's own dict, as the C#'s plan of the
    same fields), and where its window goes (menu_place, menu_beside)."""
    def layout(original):
        def menu_layout(entries, scale, measure, max_width=None):
            table = {}

            def measured(role, text, at, wrap):
                found = measure(role, text, at, wrap)
                table[(role, text if text else " ", max(1, int(at)), _flags(wrap))] = (int(found[0]), int(found[1]))
                return found
            reference = original(entries, scale, measured, max_width)
            found = ask("menu_layout_kept", entries=wire(entries), scale=float(scale),
                        max_width=None if max_width is None else int(max_width),
                        measure=[[role, text, at, flags, w, h] for (role, text, at, flags), (w, h) in table.items()])
            return _kept(found, reference)
        return menu_layout

    def mirror(original):
        def menu_mirror(plan):
            reference = original(dict(plan))
            return _kept(ask("menu_mirror_kept", plan=plan_handle(plan)), reference)
        return menu_mirror

    def place(original):
        def menu_place(plan, point, work):
            found = ask("menu_place", plan=plan_handle(plan), point=wire(point), work=wire(work))
            if os.environ.get("CAR_PLAN_MUTATE") == "menuplace":
                found = [found[0] + 1, found[1]]              # the mutation checks: a window a pixel off
            elif os.environ.get("CAR_PLAN_MUTATE") == "menuplacefar":
                found = [found[0] + 5000, found[1] + 5000]    # the mutation checks: a window off its monitor
            return tuple(found)
        return menu_place

    def beside(original):
        def menu_beside(plan, beside_, work):
            found = ask("menu_beside", plan=plan_handle(plan), beside=wire(beside_), work=wire(work))
            if os.environ.get("CAR_PLAN_MUTATE") == "menuplace":
                found = [found[0], found[1] + 1]
            elif os.environ.get("CAR_PLAN_MUTATE") == "menuplacefar":
                found = [found[0] + 5000, found[1]]           # the mutation checks: a submenu off its monitor
            return tuple(found)
        return menu_beside

    _replace(module, "menu_layout", layout)
    _replace(module, "menu_mirror", mirror)
    _replace(module, "menu_place", place)
    _replace(module, "menu_beside", beside)


MODULES["codex_auto_resume.ui.popup.menuplan"] = _menuplan


def _popup_mirror(module):
    """layout.mirror(plan) of a test's own: PopupLayout.Mirror (src/gui/PopupLayout.cs) of the plan the host holds, or of the
    test's own dict as the C#'s plan of the same fields (mirror_kept); the C#'s plan in the reference's container kinds."""
    def mirror(original):
        def mirrored(plan):
            reference = original(dict(plan))
            return _kept(ask("mirror_kept", plan=plan_handle(plan)), reference)
        return mirrored

    _replace(module, "mirror", mirror)


_layout_first = MODULES["codex_auto_resume.ui.popup.layout"]
MODULES["codex_auto_resume.ui.popup.layout"] = lambda module: (_layout_first(module), _popup_mirror(module))
