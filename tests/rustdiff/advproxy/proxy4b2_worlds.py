"""The worlds of seat proxy4b2 (proxy completion part 4, the REST families, continued): the seams car-adv asks the test
back for (`{"ask": "world", "seam": ...}`, worlds.py `answer`), registered in worlds.SEAMS by one line there.

    p4b2_home   car-adv's `supervise::codex_home` (advserve ops_proxy4b2.rs): the reference's `inuse.home(runtime.paths)`
                as the test stands - its patch of `inuse.home`, the home it told, its CODEX_HOME - and only where that
                lies inside the scratch tree (this process's temporary folder) and outside this PC's real homes; else
                `{"home": None}`, which advserve refuses as `ConfigError`. Where the test named no home at all (nothing
                patched, nothing told, no CODEX_HOME) the reference would name this PC's own: nothing is computed then.
"""
from __future__ import annotations

import importlib
import os
from pathlib import Path
import tempfile


def _within(path: Path, root: Path) -> bool:
    try:
        path.relative_to(root)
    except ValueError:
        return False
    return True


def _resolved(text) -> Path | None:
    try:
        path = Path(str(text))
        return path.resolve() if path.is_absolute() else None
    except (OSError, ValueError, RuntimeError):
        return None


def scratch(text) -> bool:
    """Whether the Codex home `text` is the test's own: inside the temporary folder, outside this PC's real homes."""
    path = _resolved(text)
    root = _resolved(tempfile.gettempdir())
    if path is None or root is None or not _within(path, root):
        return False
    for name in ("USERPROFILE", "HOME"):
        profile = os.environ.get(name)
        for real in ((".codex", ".codex-auto-resume") if profile else ()):
            found = _resolved(Path(profile) / real)
            if found is not None and _within(path, found):
                return False
    return True


def _home(runtime, capability, code, home_text=None):
    from . import worlds
    inuse = importlib.import_module("codex_auto_resume_advanced.codex.inuse")
    paths = getattr(runtime, "paths", None)
    patched = worlds._patched(inuse, "home")
    if patched is not None:
        found = patched(paths)
    else:
        told = inuse.told(paths)
        if told is not None:
            found = told[1]
        elif os.environ.get("CODEX_HOME"):
            from codex_auto_resume import config
            found = config.codex_home()
        else:
            return {"home": None}
    return {"home": str(found) if found is not None and scratch(found) else None}


SEAMS = {"p4b2_home": _home}
