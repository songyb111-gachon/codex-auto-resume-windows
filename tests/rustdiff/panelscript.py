"""panelscript (v0.6.29): where the panel's script that ships (car-control/assets/panel.js) differs from v0.6.26's.

The frozen reference keeps its script. The shipped one says and saves what is true where that one did not, and CHANGED names
each top-level piece of the script (a function, a variable) that moved and why; every other piece is the reference's,
character for character, in its order, so anything else that moves fails here (`check`). `approve` then reads a reference
answer that carries the script - the page, a resources/read reply - as if it carried the shipped one, and the diffs hold
the rest of it as before.
"""
from __future__ import annotations

import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]
SHIPPED = ROOT / "src" / "rust" / "crates" / "car-control" / "assets" / "panel.js"
REFERENCE = ROOT / "src" / "codex_auto_resume" / "mcp" / "assets" / "panel.js"

SAVE = "Save sends what the person changed on this page, and shows what stands now"
KEYBOARD = "the keyboard stays where the person was when what they pressed draws the page anew"
UNREAD = "a list that could not be read is said, not shown as nothing waiting"
NO_STATE = "a refused or foreign result is no state, and a refusal is said"
ROWS = "a start, a pause or a resume that was confirmed reads the state again, so no row goes on saying what it undid"
ONE_SAVE = "one Save goes at a time, and a choice made while one is out or was not answered is never left out of the next"
PREVIEWED = "the preview shows the answer to what is chosen now, with the words stored now"
GIVEN_UP = "a clock put back or a call nobody answers does not stop the page from reading its state again"
CHANGED = {
    "function has": SAVE, "function unedited": SAVE, "function readSettings": SAVE, "function settleDraft": SAVE,
    "function confirmOff": KEYBOARD, "function threadSwitch": KEYBOARD, "function rowKeyboard": KEYBOARD,
    "function changeThread": KEYBOARD + "; " + UNREAD, "function renderRecovery": KEYBOARD + "; " + ROWS,
    "function redraw": KEYBOARD, "function regain": KEYBOARD, "function focusOn": KEYBOARD,
    "function renderPending": UNREAD, "function unreadPending": UNREAD,
    "var REFUSED": NO_STATE, "function initialData": NO_STATE, "function handed": NO_STATE,
    "function hostChanged": NO_STATE,
    "function readAgain": ROWS, "function readRowsAgain": ROWS, "function stateAgain": ROWS, "function busy": ROWS,
    "function handsOn": ROWS,
    "var SAVING": ONE_SAVE,
    "var UNSURE": ONE_SAVE,
    "var FOOTER": ONE_SAVE,
    "function saveSettings": ONE_SAVE,
    "function unsure": ONE_SAVE,
    "function unsaved": ONE_SAVE,
    "function renderFooter": ONE_SAVE,
    "function drawState": ONE_SAVE,
    "function choiceField": "a Custom... with nothing chosen stays one when the page is drawn anew",
    "var PREVIEW": PREVIEWED,
    "function refreshPreview": PREVIEWED,
    "var READING": GIVEN_UP,
    "var OWN_CALLS": GIVEN_UP,
    "var GIVEN_UP_MS": GIVEN_UP,
    "function lately": GIVEN_UP,
    "function callsOut": GIVEN_UP,
    "function callTool": GIVEN_UP,
    "function numberField": "a number past the administrator's ceiling is shown as it is saved",
    "function duration": "a wait over an hour is said whole",
    "function renderCompatibility": "J13 shows the grade the watcher acts on beside the overall grade",
    "function render": "; ".join((SAVE, KEYBOARD, UNREAD, NO_STATE, ROWS)),
}
PIECE = re.compile(r"^(function|var) (\w+)", re.M)


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def pieces(script: str) -> list:
    """[(name, text)] in order: each top-level function or variable with the comment lines right above it, and what comes
    before the first of them under ''."""
    lines, starts = script.splitlines(keepends=True), []
    for number, line in enumerate(lines):
        found = PIECE.match(line)
        if found:
            first = number
            while first and lines[first - 1].startswith("//"):
                first -= 1
            starts.append((first, " ".join(found.groups())))
    out = [("", "".join(lines[:starts[0][0]]))]
    for (first, name), (end, _) in zip(starts, starts[1:] + [(len(lines), "")]):
        out.append((name, "".join(lines[first:end])))
    return out


def check(shipped: str | None = None, reference: str | None = None) -> list:
    """What differs that CHANGED does not name, and what it names that does not differ."""
    ours = pieces(read(SHIPPED) if shipped is None else shipped)
    theirs = pieces(read(REFERENCE) if reference is None else reference)
    found = []
    left = [(name, text.rstrip()) for name, text in ours if name not in CHANGED]
    right = [(name, text.rstrip()) for name, text in theirs if name not in CHANGED]
    if [name for name, _ in left] != [name for name, _ in right]:
        found.append("the pieces are not the reference's, in its order: %s" % sorted(
            {name for name, _ in left} ^ {name for name, _ in right}))
    else:
        found += ["%s differs and is not named in CHANGED" % a[0] for a, b in zip(left, right) if a != b]
    ours, theirs = dict(ours), dict(theirs)
    found += ["%s is named in CHANGED and does not differ" % name for name in CHANGED
              if name not in ours or ours[name] == theirs.get(name)]
    return found


# Only the light scrollbar changes. Keep the raised fallback for browsers without light-dark().
THUMB = "::-webkit-scrollbar-thumb { min-height: var(--space-xxl); min-width: var(--space-xxl); background: var(--raised);"
COLOUR = "background-color: light-dark(var(--card-ground), var(--raised));"


def approve_thumb(text):
    """The one extra declaration, including when a page is embedded in a JSON stream."""
    if THUMB not in text:
        return text
    start = THUMB + "\n                            "
    old = start + "background-clip:"
    new = start + COLOUR + "\n                            background-clip:"
    for _ in range(4):
        text = text.replace(old, new)
        old, new = (json.dumps(each)[1:-1] for each in (old, new))
    return text


def approve(data):
    """The reference's answer (bytes or text) with its script, wherever it stands - as text or as JSON escapes it - replaced
    by the shipped one. `check` must be clean first."""
    raw = isinstance(data, (bytes, bytearray))
    if raw and b"function unedited" not in data and b"::-webkit-scrollbar-thumb" not in data:
        return data
    text = bytes(data).decode("utf-8", "surrogateescape") if raw else data
    text = approve_thumb(text)
    if "function unedited" not in text:
        return text.encode("utf-8", "surrogateescape") if raw else text
    problems = check()
    if problems:
        raise AssertionError("panelscript: " + "; ".join(problems))
    for ascii_only in (True, False):
        was, now = read(REFERENCE), read(SHIPPED)
        for _level in range(4):
            text = text.replace(was, now)
            was, now = (json.dumps(each, ensure_ascii=ascii_only)[1:-1] for each in (was, now))
    return text.encode("utf-8", "surrogateescape") if raw else text
