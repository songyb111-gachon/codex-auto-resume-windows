"""Seat proxy5k: fleet_view on Rust (test_advanced_fleet) - engine/fleet.py's functions a test calls by name, control/
fleet.py's two commands, and the world of the code `runtime._code_of(FLEET_VIEW)` hands a test, as car-adv's
(car_adv::engine::fleet, car_adv::control::fleet; advserve `p5k`, examples/advserve/ops_proxy5k.rs).

What car-adv decides is car-adv's: every check of a folder, of this PC's file and of a peer's, the pass, the stamps
and the journal, LATE. What it touches is the test's: each file call car-adv makes is asked here (`p5k_fs`) and made
with this process's own `os` - so a test's patched `os.lstat`, `os.replace` or `os.scandir` answers car-adv as it
answers the reference, and no call of advserve's reaches a folder or a share itself. A function of engine.fleet the test
replaced (`patch.object(fleet, "_read_one", ...)`) is asked in car-adv's place (`p5k_helper`; each request names them,
`replaced`). The code's hands are the test's: `code._status`, `code._spawn` (its thread, or `inline`), the worker's
`is_alive()`, `code._clock`; the folders it guards are the reference's `_guarded(paths)` as the test patched
`inuse.home` and `config.codex_home`. A pass the test's spawn runs on a thread of its own is answered on that thread
through the side channel (proxy5k_side.py); one run inline is run inside the call that runs it.

Kept the reference's: `_status_now` (core's store, settings and version: the entry points' - S7.2e2 left car-adv's
`status` seam for them), `_thread` (the spawn a test hands, a thread of this process), the constants.
"""
from __future__ import annotations

import sys
import threading
import time

from .pipe import PIPE, plain
from .proxy5k_side import SIDE

ENGINE = "codex_auto_resume_advanced.engine.fleet"
CARD = "codex_auto_resume_advanced.control.fleet"
# engine.fleet's functions a test may replace, which car-adv asks in its own place
HELPERS = ("_linked", "folder_problem", "_read_one", "read_peers", "write")


def _engine():
    return sys.modules[ENGINE]


def _replaced() -> list:
    module = sys.modules.get(ENGINE)
    if module is None:
        return []
    return [name for name in HELPERS if getattr(module, name, None) is not FORWARDERS.get(name)]


def _rust(runtime) -> bool:
    from .runtime import Runtime
    return isinstance(runtime, Runtime)


class _Direct:
    """The test's side of a function it called by name: no runtime, no code."""

    _session = None

    def raised(self, reply):
        from .runtime import _Session
        return _Session.raised(self, reply)

    def answer(self, line):
        if line.get("ask") != "world":
            raise LookupError(line.get("ask"))
        from . import worlds
        return plain(worlds.SEAMS[line["seam"]](None, line.get("capability"), None, *(line.get("args") or [])))


_DIRECT = _Direct()
_CONTEXT = threading.local()


def _direct_session():
    if _DIRECT._session is None:
        _DIRECT._session = PIPE.session(_DIRECT)
    return _DIRECT._session


def _direct(method, *arguments, **fields):
    session = _direct_session()
    return PIPE.request(session, "p5k", method=method, asker=session, replaced=_replaced(),
                        args=[plain(each) for each in arguments], **fields)


def _request(runtime, method, *arguments, **fields):
    return PIPE.request(runtime._session, "p5k", method=method, asker=runtime._session, replaced=_replaced(),
                        args=[plain(each) for each in arguments], **fields)


# ------------------------------------------------------------------ engine/fleet.py's functions
def alias_valid(value):
    return _direct("fleet.alias_valid", value)


def clean(value, stem=None):
    return _direct("fleet.clean", value, stem)


def document(status, alias):
    return _direct("fleet.document", status, alias)


def shown(found, now):
    return _direct("fleet.shown", found, now)


def waiting_word(stamp):
    return _direct("fleet.waiting_word", stamp)


def folder_problem(folder, paths):
    # Integration 15 part 2: the reference reads `_guarded(paths)` only once the folder's shape passed, so a folder
    # refused by its shape is INVALID even where `paths` cannot be read (test_advanced_remote_reach hands None). Where
    # the guarded homes raise, car-adv is asked with none: its shape's INVALID is the answer, anything else the raise.
    try:
        guarded = _guarded_of(paths)
    except Exception:
        found = _direct("fleet.folder_problem", folder, [])
        if found == "invalid":
            return found
        raise
    return _direct("fleet.folder_problem", folder, guarded)


def _linked(path):
    return _direct("fleet._linked", str(path))


def _read_one(path, stem):
    return _direct("fleet._read_one", str(path), stem)


def read_peers(folder, own, step=None):
    held = getattr(_CONTEXT, "steps", None)
    _CONTEXT.steps = step
    try:
        kept, ignored, held_now = _direct("fleet.read_peers", str(folder), own, step is not None)
    finally:
        _CONTEXT.steps = held
    return kept, ignored, held_now


def write(folder, alias, value, wrote_before=None):
    return _direct("fleet.write", str(folder), alias, value, wrote_before)


def remove_old_name(folder, alias):
    return _direct("fleet.remove_old_name", str(folder), alias)


def seen_path(paths):
    return _direct("fleet.seen_path", str(paths.home))


def read_seen(paths):
    return _direct("fleet.read_seen", str(paths.home))


_CALLS = {}
_CALLS_LOCK = threading.Lock()


def bounded(call, bound=None):
    """car-adv's `bounded` (control::fleet): `call` run on a thread of this process's named `car-fleet-access`, waited
    on `bound` seconds at most (the module's BOUND as it stands now where none is named)."""
    with _CALLS_LOCK:
        number = len(_CALLS) + 1
        while number in _CALLS:
            number += 1
        _CALLS[number] = call
    try:
        return _direct("fleet.bounded", number, bound=_engine().BOUND if bound is None else bound)
    finally:
        with _CALLS_LOCK:
            _CALLS.pop(number, None)


FORWARDERS = {name: found for name, found in (
    ("alias_valid", alias_valid), ("clean", clean), ("document", document), ("shown", shown),
    ("waiting_word", waiting_word), ("folder_problem", folder_problem), ("_linked", _linked),
    ("_read_one", _read_one), ("read_peers", read_peers), ("write", write), ("remove_old_name", remove_old_name),
    ("seen_path", seen_path), ("read_seen", read_seen), ("bounded", bounded))}


# ------------------------------------------------------------------ control/fleet.py's commands
def card_view(runtime, *, now=None):
    if not _rust(runtime):
        return sys.modules[CARD].view.__advproxy_reference__(runtime, now=now)
    return _request(runtime, "card.view", now)


def card_save(runtime, alias, folder, generation):
    if not _rust(runtime):
        return sys.modules[CARD].save.__advproxy_reference__(runtime, alias, folder, generation)
    return _request(runtime, "card.save", alias, folder, generation, bound=_engine().BOUND)


card_view.__name__ = card_view.__qualname__ = "view"
card_save.__name__ = card_save.__qualname__ = "save"


# ------------------------------------------------------------------ what car-adv asks (worlds.SEAMS)
def _said(work):
    """A seam's answer as ops_proxy5k reads it: {"ok": value}, or what the test's call raised, by class."""
    try:
        return {"ok": plain(work())}
    except BaseException as error:     # noqa: BLE001 - every raise is the test's answer, said by class
        return {"raised": type(error).__name__, "os": isinstance(error, OSError)}


def _stat(found) -> dict:
    """What an `os.stat_result` (or a test's stand-in for one) says: what it lacks is None."""
    def whole(name):
        value = getattr(found, name, None)
        return None if value is None else str(int(value))
    return {"mode": whole("st_mode"), "size": whole("st_size"), "attributes": whole("st_file_attributes"),
            "tag": whole("st_reparse_tag"), "dev": whole("st_dev"), "ino": whole("st_ino")}


def _latin(raw) -> str:
    return bytes(raw).decode("latin-1")


def _scandir(folder, most):
    import os
    names = []
    with os.scandir(folder) as entries:
        for entry in entries:
            names.append(entry.name)
            if len(names) >= most:
                break
    return names


def _read(path, limit):
    with open(path, "rb") as stream:
        return _latin(stream.read(limit + 1))


def _read_checked(path, limit, before):
    import os
    with open(path, "rb") as stream:
        after = os.fstat(stream.fileno())
        if (before.get("dev"), before.get("ino")) != (str(after.st_dev), str(after.st_ino)):
            return {"same": False}
        return {"same": True, "bytes": _latin(stream.read(limit + 1))}


def _temporary(folder, prefix, suffix, data, sync):
    import os
    import tempfile
    descriptor, temporary = tempfile.mkstemp(dir=folder, prefix=prefix, suffix=suffix)
    written = None
    try:
        with os.fdopen(descriptor, "wb") as stream:
            stream.write(data.encode("latin-1"))
            if sync:
                stream.flush()
                os.fsync(stream.fileno())
    except BaseException as error:     # noqa: BLE001 - said by class: car-adv removes the temporary then
        written = {"raised": type(error).__name__, "os": isinstance(error, OSError)}
    return {"path": temporary, "written": written}


def _fs(runtime, capability, code, op, *args):
    import os

    def work():
        if op == "lstat":
            return _stat(os.lstat(args[0]))
        if op == "stat":
            return _stat(os.stat(args[0]))
        if op == "islink":
            return os.path.islink(args[0])
        if op == "isjunction":
            return os.path.isjunction(args[0])
        if op == "realpath":
            return os.path.realpath(args[0])
        if op == "scandir":
            return _scandir(*args)
        if op == "read":
            return _read(*args)
        if op == "read_checked":
            return _read_checked(*args)
        if op == "temporary":
            return _temporary(*args)
        if op == "replace":
            return os.replace(args[0], args[1])
        if op == "unlink":
            return os.unlink(args[0])
        if op == "makedirs":
            return os.makedirs(args[0], exist_ok=True)
        raise LookupError(op)
    return _said(work)


def _paths(runtime):
    return runtime.paths if runtime is not None else getattr(_CONTEXT, "paths", None)


def _guarded_of(paths, held=False) -> list:
    """The reference's own `_guarded(paths)`: the home, `inuse.home(paths)` and `config.codex_home()` as the test
    patched them (no file call: a test that patched `os.lstat` to fail meets none here). `held`: each one but the home
    held to the run's temp tree as well (worlds._inside_run, the lane guard's check) - for the pass and the save, which
    look at them on the file system."""
    homes = [str(each) for each in _engine()._guarded(paths)]
    if not held:
        return homes
    from .worlds import _inside_run
    return homes[:1] + [str(_inside_run(each, "Codex home")) for each in homes[1:]]


def _guarded(runtime, capability, code):
    return _said(lambda: _guarded_of(_paths(runtime), held=True))


def _helper(runtime, capability, code, name, *args):
    module = _engine()
    if name == "folder_problem":
        args = (args[0], _paths(runtime))
    elif name == "read_peers":
        # the reference hands its pass's `self._step`; a replacement handed here steps nothing of car-adv's
        args = (args[0], args[1], lambda: None)
    return _said(lambda: getattr(module, name)(*args))


def _held(runtime, code) -> dict:
    """What a test set on fleet_view's code (`code._status = ...`), and the workers spawned for it: the RustCode's own
    attributes, or - for a runtime whose code no test asked for (`runtime._code_of`) - a place of the runtime's."""
    if code is not None:
        return code.__dict__
    return runtime.__dict__.setdefault("_p5k_fleet", {}) if runtime is not None else {}


def _code_set(code, name):
    return code.__dict__.get(name) if code is not None else None


def _status(runtime, capability, code, now):
    made = _code_set(code, "_status") or (lambda at: _engine()._status_now(runtime.paths, at))
    return _said(lambda: made(now))


def _clock(runtime, capability, code):
    return _said(lambda: (_code_set(code, "_clock") or time.monotonic)())


def _side_answer(line):
    from . import worlds
    return plain(worlds.SEAMS[line["seam"]](_side_runtime(line), "fleet_view", _side_code(line),
                                           *(line.get("args") or [])))


def _side_runtime(line):
    owner = PIPE.sessions.get(line.get("session"))
    return owner if _rust(owner) else None


def _side_code(line):
    runtime = _side_runtime(line)
    return runtime._code.get("fleet_view") if runtime is not None else None


def _runner(runtime, job):
    """The `run` a test's spawn is handed: the pass, on the thread the spawn runs it on - inline, inside the call that
    holds the pipe (`job.run`), or on a thread of the test's (`job.start`, its questions answered there)."""
    def run():
        if PIPE.lock._is_owned():
            _request(runtime, "job.run", job=job)
            return
        SIDE.serve(job, _side_answer, start=lambda: _request(runtime, "job.start", job=job))
    return run


def _spawn(runtime, capability, code, job):
    def work():
        SIDE.ensure(runtime._session)
        made = _code_set(code, "_spawn") or _engine()._thread
        held = _held(runtime, code)
        try:
            worker = made(_runner(runtime, job))
        except BaseException:
            held["_worker"] = None
            raise
        held.setdefault("_p5k_workers", {})[job] = worker
        held["_worker"] = worker
        return job
    return _said(work)


def _alive(runtime, capability, code, handle):
    return _said(lambda: _held(runtime, code)["_p5k_workers"][handle].is_alive())


def _serve(runtime, capability, code, job):
    """A thread of the test's named as the reference's `bounded` names its own, answering the access `job`."""
    def work():
        SIDE.ensure(runtime._session if runtime is not None else _direct_session())
        held = SIDE.register(job)
        threading.Thread(target=SIDE.serve, args=(job, _side_answer), kwargs={"held": held}, daemon=True,
                         name="car-fleet-access").start()
        return None
    return _said(work)


def _call(runtime, capability, code, number):
    return _said(lambda: _CALLS[number]())


def _step(runtime, capability, code):
    return _said(lambda: (getattr(_CONTEXT, "steps", None) or (lambda: None))())


SEAMS = {"p5k_fs": _fs, "p5k_guarded": _guarded, "p5k_helper": _helper, "p5k_status": _status,
         "p5k_clock": _clock, "p5k_spawn": _spawn, "p5k_alive": _alive, "p5k_serve": _serve, "p5k_call": _call,
         "p5k_step": _step}


# ------------------------------------------------------------------ the code itself
def code_attribute(code, name):
    """`code._give_up_late` of fleet_view's RustCode (worlds.py): car-adv's FleetView's, as a test calls it between
    two accesses of a pass (test_a_slow_pass_of_quick_accesses_is_not_late); None for any other name."""
    if code.capability != "fleet_view" or name != "_give_up_late":
        return None
    return lambda: _request(code._runtime, "code.give_up_late")
