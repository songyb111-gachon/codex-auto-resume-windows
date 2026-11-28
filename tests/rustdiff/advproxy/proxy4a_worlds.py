"""Seat proxy4a's asked world: window_anchor's (advserve worlds_proxy4a.rs). Each seam answers with what the test set on
the code (`code._session`, `_told`, `_make_backend`, `_begin`, `_log`), else the reference's own default for it - but
never a process or a Codex session of this PC: the request starts through `subprocess.Popen` only where the test
patched it (`worlds._patched`'s rule), and a usage read with no session of the test's refuses (no Codex is opened).

    SEAMS    every seam by its name (worlds.py takes them in)
"""
from __future__ import annotations

import subprocess

from .pipe import PIPE, plain


def _set(code, name):
    return code.__dict__.get(name) if code is not None else None


def _anchor():
    import importlib
    return importlib.import_module("codex_auto_resume_advanced.engine.anchor")


def _objects(runtime):
    return runtime.__dict__.setdefault("_proxy4a_objects", {})


def _keep(runtime, found):
    objects = _objects(runtime)
    number = len(objects) + 1
    objects[number] = found
    return {"object": number}


def _told(runtime, capability, code):
    told = _set(code, "_told")
    found = told() if told is not None else _anchor().inuse.told(runtime.paths)
    return None if found is None else [str(each) for each in found]


def _backend(runtime, capability, code):
    make = _set(code, "_make_backend")
    made = make() if make is not None else __import__('rustdiff_advproxy.worlds', fromlist=['_default_backend'])._default_backend(_anchor(), runtime.paths)
    return {"argv": [str(each) for each in made._argv()],
            "environment": [[str(name), str(value)] for name, value in made._environment().items()]}


def _session(runtime, capability, code):
    """`with self._session() as session`: the test's session, entered. With none of the test's, the read refuses - the
    reference would open the advanced Session against the told Codex, which nothing here opens."""
    opened = _set(code, "_session")
    if opened is None:
        raise LookupError("advproxy opens no Codex session")
    made = opened()
    entered = made.__enter__()
    return _keep(runtime, (made, entered))


def _call(runtime, capability, code, number, method, params):
    return plain(_objects(runtime)[number][1].call(method, params))


def _exit(runtime, capability, code, number):
    made, _entered = _objects(runtime).pop(number, (None, None))
    if made is not None:
        made.__exit__(None, None, None)


def _begin(runtime, capability, code, number):
    """The test's `begin(target)` (else the reference's daemon thread), the target car-adv's waiting thread."""
    import threading

    def target():
        PIPE.request(runtime._session, "proxy4a", method="begun", number=number)
    begin = _set(code, "_begin")
    if begin is not None:
        begin(target)
    else:
        threading.Thread(target=target, daemon=True).start()


def _log(runtime, capability, code, line):
    (_set(code, "_log") or _anchor()._log_line)(line)


def _real_popen(found) -> bool:
    return isinstance(found, type) and found.__module__ == "subprocess" and found.__name__ == "Popen"


def _popen(runtime, capability, code, argv, folder, environment, plain_request=False):
    """`start_request`: the test's patch of `anchor.start_request` where it made one (handed the test's Backend), else
    the test's `subprocess.Popen`, called as the reference calls it; the real one is never called here (OSError, as a
    codex.exe that cannot be started)."""
    from pathlib import Path
    from codex_auto_resume.win.kernel import NO_WINDOW
    from .worlds import _patched
    start = _patched(_anchor(), "start_request")
    if start is not None:
        make = _set(code, "_make_backend")
        backend = make() if make is not None else __import__('rustdiff_advproxy.worlds', fromlist=['_default_backend'])._default_backend(_anchor(), runtime.paths)
        return _keep(runtime, start(backend, Path(folder), plain=bool(plain_request)))
    popen = subprocess.Popen
    if _real_popen(popen):
        raise OSError("advproxy starts no process")
    made = popen(list(argv), cwd=str(folder), stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                 stderr=subprocess.PIPE, env=dict(environment), creationflags=NO_WINDOW, shell=False)
    return _keep(runtime, made)


def _communicate(runtime, capability, code, number, timeout):
    process = _objects(runtime)[number]
    printed, errors = process.communicate(timeout=timeout)
    return {"code": process.returncode, "printed": plain(printed or b""), "errors": plain(errors or b"")}


def _kill(runtime, capability, code, number):
    _objects(runtime)[number].kill()


SEAMS = {"anchor_told": _told, "anchor_backend": _backend, "anchor_session": _session, "anchor_call": _call,
         "anchor_exit": _exit, "anchor_begin": _begin, "anchor_log": _log, "anchor_popen": _popen,
         "anchor_communicate": _communicate, "anchor_kill": _kill}
