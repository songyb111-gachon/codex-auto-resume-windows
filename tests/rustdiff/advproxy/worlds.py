"""The worlds of the shipped codes (maintainer Q3 (c), completion part 1): what car-adv's own code of a shipped capability
asks of the outside world, answered with the reference's own function for it at the time of the ask (advserve
`worlds.rs` asks `{"ask": "world", "capability", "seam", "args"}`).

A test reaches a shipped code with `runtime._code_of(definition)`: on Rust that is a `RustCode` - the code car-adv made
stands behind it, and what the test sets on it (`code._stop = ...`, `code._home = root`) is what the seams below read,
as the reference's own code reads its `self._stop or ipc.stop_turn`. Each seam looks the reference's module up when it
is asked (`usagestop.ipc.stop_turn`, `usage.inuse.home`), so a test's `patch.object` of it is what car-adv meets.

    SEAMS       every seam by its name: the reference's own call for it
    MODULES     the reference's module each capability's seams are looked up in
"""
from __future__ import annotations

import contextlib
import importlib

from .pipe import PIPE, plain

MODULES = {
    "usage_meter": "engine.usage", "usage_wrap_up": "engine.usage", "usage_pause": "engine.usagestop",
    "reset_message": "engine.resetmessage", "reset_credit": "engine.credits",
    "empty_response": "engine.emptyreply", "subagent_parent": "engine.subagent", "goal_continuation": "engine.goal",
    "prompt_queue": "engine.promptqueue",
    "start_with_codex": "control.codexstart", "open_codex_button": "control.opencodex",
    "window_anchor": "engine.anchor",
    # seat proxy4a2: keep_going's looks are empty_response's (car-adv's LookWorld), through its own module
    "keep_going": "engine.keepgoing",
    # seat proxy5a2: marker_free's session through its own class (proxy5a2_goal.py)
    "marker_free_continuation": "engine.markerfree",
    "steer_send": "engine.steer",   # seat proxy5f3 (proxy5f3_steer.py)
}

# The reference's class of each code whose own methods a seam calls on a shadow of the code (`_Shadow`).
CLASSES = {"goal_continuation": "GoalContinuation", "marker_free_continuation": "MarkerFreeContinuation",
           "empty_response": "EmptyResponse",
           "subagent_parent": "SubagentParent", "prompt_queue": "PromptQueue"}


class RustCode:
    """A shipped capability's code, car-adv's: what a test sets on it is kept here for its seams to read; what it
    reads of it (`code._home`) is what it set, else the reference's default (None)."""

    def __new__(cls, runtime=None, capability=None):
        # seat proxy5a2: each capability's code of a class of its own (`type(code)`), whose attribute sets land on the
        # capability's code class - a test's `type(code).records = ...` patches it as on the reference
        if cls is RustCode and capability is not None:
            cls = _rust_class(capability)
        return object.__new__(cls)

    def __init__(self, runtime, capability):
        object.__setattr__(self, "_runtime", runtime)
        object.__setattr__(self, "capability", capability)

    def __getattr__(self, name):
        if name.startswith("__"):
            raise AttributeError(name)
        if name in self.PRIVATE.get(self.capability, ()):
            # the reference's private memory a test reads (seat proxy4a2): car-adv's test seam, read at each look
            return self._runtime._call("code_call", self.capability, name, [])
        if name == "_session" and self.capability in ("goal_continuation", "marker_free_continuation"):
            # seat proxy5a2: the code's own `_session()` a test asks for - the one car-adv's world opens (`session`)
            return lambda: _class(self.capability)._session(_Shadow(self._runtime, self))
        made = self.MADE.get(self.capability, {}).get(name)
        if made is not None:
            # seat proxy5a3: an attribute of the code a test reaches (codex_chat's `channel`), or a hook it calls
            return made(self)
        own = __import__(__spec__.parent + ".proxy5k_fleet", fromlist=["x"]).code_attribute(self, name)   # seat proxy5k
        if own is not None:
            return own
        # seat proxy5c2: a listed method before the private-name test (the pause's `_mark()`)
        if name in self.METHODS.get(self.capability, ()):
            return lambda *arguments: self._runtime._call("code_call", self.capability, name, list(arguments))
        if name.startswith("_"):
            return None
        if name in self.POINTS.get(self.capability, {}):
            # a hook a test calls on the code itself, car-adv's (seat proxy5b2: the resident's tick)
            return self.POINTS[self.capability][name].__get__(self)
        if name in self.OWN.get(self.capability, ()):
            # seat proxy5a2: a hook whose route or channel is the code itself (`made.unloaded(record) is made`)
            from .proxy4a_codes import _said
            def own(*arguments):
                found = self._runtime._call("code_call", self.capability, name, list(arguments))
                return self if isinstance(found, dict) and found.get("self") else _said(found)
            return own
        if name in self.SAID.get(self.capability, ()):
            # seat proxy5a: a hook a test calls on the code, its answer said as the reference's (DEFER, a word)
            from .proxy4a_codes import _said
            return lambda *arguments: _said(self._runtime._call("code_call", self.capability, name, list(arguments)))
        steered = __import__(__spec__.parent + ".proxy5f3_steer", fromlist=["x"]).method(self, name)   # seat proxy5f3
        if steered is not None:
            return steered
        hooked = __import__(__spec__.parent + ".proxy5f_codes", fromlist=["x"]).hook(self, name)   # seat proxy5f
        if hooked is not None:
            return hooked
        raise AttributeError("advproxy: %s of car-adv's %s is not forwarded" % (name, self.capability))

    def __setattr__(self, name, value):
        object.__setattr__(self, name, value)
        if value is None and name in self.UNBINDS.get(self.capability, ()):
            # seat proxy5h2: a fault of the capability's own (`code._scoped = None`), car-adv's code unbound too
            self._runtime._call("code_call", self.capability, name, [None])

    # The code's own methods a surface or a test calls, car-adv's (advserve `code_call`).
    # seat proxy5c2: the pause's private `_mark()` a test calls (test_advanced_usage_switch), listed so it is no None
    METHODS = {"usage_pause": ("notices", "holding", "holds", "_mark"), "stop_hook_continuation": ("tick",)}
    # {capability: {name: function(code, *arguments)}} the seats' own hooks of a code (proxy5b3_resident.py)
    POINTS = {}
    # The private attributes of a code a test reads, car-adv's (advserve `code_call`): window_anchor's occasion held
    # between its two reads (car-adv `WindowAnchor::pending_seen`, a test seam).
    PRIVATE = {"window_anchor": ("_pending",)}
    # The hooks a test calls on the code by name, car-adv's (advserve `code_call`; seat proxy5a).
    SAID = {"silent_continuation": ("delivery",),
            # seat proxy5h: goal_continuation's P3 `gate(name, record, facts)` (advserve ops_proxy5h `code_call`)
            "goal_continuation": ("gate",)}
    # The state a test takes from a code (`code._scoped = None`), car-adv's too (advserve ops_proxy5h `code_call`).
    UNBINDS = {"window_anchor": ("_scoped",)}
    # The hooks a test calls on the code whose route is the code itself (advserve `code_call`; seat proxy5a2).
    OWN = {"goal_continuation": ("unloaded",)}
    # What a test reaches on the code by name, made by a factory of the code (seat proxy5a3: proxy5a3_chat.MADE).
    MADE = {}


class _OfCapability(type):
    """`type(code)` of a RustCode (seat proxy5a2): what a test sets on it is set on the capability's code class
    (pipe.py `_code_classes`) - the reference's, or its forwarder - where patched_hooks reads it."""

    def __setattr__(cls, name, value):
        capability = cls.__dict__.get("_capability")
        if capability is not None and not name.startswith("__"):
            from .pipe import _code_classes
            made = dict(_code_classes()).get(capability)
            if made is not None:
                setattr(made, name, value)
                return
        super().__setattr__(name, value)


_BY_CAPABILITY = {}


def _rust_class(capability):
    found = _BY_CAPABILITY.get(capability)
    if found is None:
        found = _OfCapability("RustCode", (RustCode,), {"_capability": capability})
        _BY_CAPABILITY[capability] = found
    return found


def _module(capability):
    return importlib.import_module("codex_auto_resume_advanced." + MODULES.get(capability, "engine.usage"))


def _set(code, name):
    found = code.__dict__.get(name) if code is not None else None
    return found


def _not_this_pcs(home):
    """`home`, unless it is this PC's own Codex home (seat proxy4a2): a test that set no home of its own and patched no
    `inuse.home` would have car-adv read the real `%USERPROFILE%\\.codex` through the reference's default - refused
    here as the refusing world refuses (AdapterError), so no code advserve makes reads it."""
    import os
    from pathlib import Path
    real = Path(os.path.expanduser("~")) / ".codex"
    try:
        if Path(os.fspath(home)).resolve() == real.resolve():
            from codex_auto_resume.domain.errors import AdapterError
            raise AdapterError("advproxy: this PC's own Codex home is never read")
    except (OSError, TypeError, ValueError):
        pass
    return home


def _inside_run(found, what):
    """A default the reference resolved (a Codex home, an engine's path) - which the lane guard (ledger.py
    `lane_environment`) puts inside the run's temp tree: one outside it raises PermissionError here, so a seat whose
    seam would hand car-adv this PC's Codex home, installation or engine goes red instead (seat proxy4a2). A test's own
    explicit value never comes here."""
    import os
    import tempfile
    if found is None:
        return found
    try:
        path = os.path.normcase(os.path.realpath(os.fspath(found)))
        root = os.path.normcase(os.path.realpath(tempfile.gettempdir()))
    except (OSError, TypeError, ValueError):
        return found
    # outside the run and there: this PC's (a path that is not there - the lanes' missing engine - reaches nothing)
    if path != root and not path.startswith(root.rstrip("\\/") + os.sep) and os.path.exists(path):
        raise PermissionError("advproxy: a default %s outside the run's temp tree: %s" % (what, found))
    return found


def _default_home(runtime, capability):
    """`inuse.home(paths)` as the reference falls back to it: never this PC's own Codex home, never outside the run."""
    return _inside_run(_not_this_pcs(_module(capability).inuse.home(runtime.paths)), "Codex home")


def _default_backend(module, paths):
    """`inuse.backend(paths)`: a test's patch of it as it is; the reference's own discovery only where what it found
    lies inside the run (its engine's path and its Codex home)."""
    make = module.inuse.backend
    made = make(paths)
    if getattr(make, "__module__", "") == "codex_auto_resume_advanced.codex.inuse":
        _inside_run(getattr(made, "codex_exe", None), "engine")
        _inside_run(getattr(made, "codex_home", None), "Codex home")
    return made


def _home(runtime, capability, code):
    found = _set(code, "_home")
    return found if found is not None else _default_home(runtime, capability)


def _gate(runtime, number):
    """`gate` as the reference hands it to ipc: called, a context manager whose `permitted` is core's guard's answer -
    car-adv's gate entered and left over the pipe, while the seam's ask waits."""
    @contextlib.contextmanager
    def entered():
        permitted = PIPE.request(runtime._session, "gate", gate=number, method="enter")
        try:
            yield permitted
        finally:
            PIPE.request(runtime._session, "gate", gate=number, method="exit")
    return entered


def _turn(name, attribute):
    def seam(runtime, capability, code, thread, other, gate):
        act = _set(code, attribute) or getattr(_module(capability).ipc, name)
        return plain(act(thread, other, gate=_gate(runtime, gate)))
    return seam


def _running(runtime, capability, code, home):
    module = _module(capability)
    return list(module.Turns(home).running(booted=module.booted_of(runtime.paths)))


def _latest(runtime, capability, code, home, thread):
    found = _module(capability).Turns(home).latest(thread)
    return None if found is None else {"status": found.status, "ordinal": found.ordinal, "turn_id": found.turn_id}


def _between(runtime, capability, code, home, thread, after, before):
    return _module(capability).Turns(home).between(thread, after, before)


def _source(runtime, capability, code, home):
    from codex_auto_resume.codex import LocalSource
    LocalSource(home)


def _source_latest(runtime, capability, code, home, thread, widened):
    from codex_auto_resume.codex import LocalSource
    from codex_auto_resume.domain.plughands import Widening
    source = LocalSource(home)
    source.widened = frozenset({Widening.EVERY_DESKTOP}) if widened else frozenset()
    return plain(source.latest(thread))


def _locale(runtime, capability, code):
    from codex_auto_resume import continuation, settings
    return continuation.resolve_locale(settings.load(runtime.paths.settings_file))


def _keep(runtime, found):
    objects = runtime.__dict__.setdefault("_world_objects", {})
    number = len(objects) + 1
    objects[number] = found
    return {"object": number}


def _backend(runtime, capability, code):
    return _keep(runtime, _default_backend(_module(capability), runtime.paths))


def _session_error(error):
    from codex_auto_resume.domain.errors import AdapterError
    from codex_auto_resume_advanced.codex.protocol import SessionRefused
    if isinstance(error, SessionRefused):
        return {"__session_error__": "SessionRefused"}
    if isinstance(error, AdapterError):
        if type(error).__name__ == "RefusedByCodex":
            return {"__session_error__": "RefusedByCodex", "method": getattr(error, "method", None),
                    "number": getattr(error, "code", None)}
        return {"__session_error__": "AdapterError", "code": str(error.args[0]) if error.args else "adapter"}
    raise error


# seat proxy5a2: the code classes whose `_session` a test patches on the class (`patch.object(ResetCredit, "_session",
# ...)`): the patched one is the session, as the reference's code calls `self._session()`
SESSION_CLASSES = {"reset_credit": "ResetCredit"}


def _class_session(capability):
    made = getattr(_module(capability), SESSION_CLASSES.get(capability, ""), None)
    found = vars(made).get("_session") if isinstance(made, type) else None
    if found is None or getattr(found, "__qualname__", "") == made.__qualname__ + "._session":
        return None
    return found


def _open(runtime, capability, code, named):
    module = _module(capability)
    from codex_auto_resume_advanced.codex import protocol
    # seat proxy4a2: usage_meter's own `_session()` where the test set one (the reference's `_read`)
    own = _set(code, "_session") if capability == "usage_meter" else None
    patched = _class_session(capability) if own is None else None
    if patched is not None:
        try:
            return _keep(runtime, patched(_Shadow(runtime, code)))
        except Exception as error:   # noqa: BLE001 - said as the session's own raise, or re-raised
            return _session_error(error)
    # seat proxy5f: reset_message's `_session()` - the class's as a test replaced it, else its `_open` (proxy5f_codes)
    if own is None and capability == "reset_message":
        own = __import__(__spec__.parent + ".proxy5f_codes", fromlist=["x"]).reset_message_session(runtime, code)
    if own is not None:
        try:
            return _keep(runtime, own())
        except Exception as error:   # noqa: BLE001 - said as the session's own raise, or re-raised
            return _session_error(error)
    try:
        return _keep(runtime, getattr(module, "Session", protocol.Session)(_default_backend(module, runtime.paths),
                                                                             capability=named))
    except Exception as error:   # noqa: BLE001 - said as the session's own raise, or re-raised
        return _session_error(error)


def _submits(found) -> bool:
    return callable(getattr(found, "submit", None)) and callable(getattr(found, "receive", None))


def _object(runtime, capability, code, number, method, arguments):
    found = runtime.__dict__.get("_world_objects", {})[number]
    if method in ("codex_exe", "served_elsewhere", "app_look"):
        return plain(getattr(found, method, None))
    try:
        if method == "__exit__":
            return found.__exit__(None, None, None)
        if method == "compatible":
            # seat proxy5a: the held backend's engine checks run again - the reference's `held[1]._compatible()`
            return plain(found._compatible())
        if method in ("submit", "receive") and not _submits(found):
            # protocol.submitted's rule: a session with no `submit` (a test's) is called whole, now (seat proxy4b3)
            from .proxy4b3_worlds import called_whole
            return called_whole(runtime, found, method, arguments)
        if method == "call":
            # seat proxy4a2: a session's `call` whole - its own where it has one, else the reference Session's
            # `receive(method, submit(method, params), params)`
            method_name, params = arguments[0], arguments[1]
            if callable(getattr(found, "call", None)):
                return plain(found.call(method_name, params))
            return plain(found.receive(method_name, found.submit(method_name, params), params))
        if method in ("submit", "receive"):
            method_name, *rest = arguments
            rest = [each for each in rest]
            if method == "submit":
                return found.submit(method_name, rest[0])
            return plain(found.receive(method_name, rest[0], rest[1]))
        return plain(getattr(found, method)(*arguments))
    except Exception as error:   # noqa: BLE001
        if method in ("app_identity", "compatible"):
            raise
        return _session_error(error)


def _key(runtime, capability, code):
    import uuid
    return str(uuid.uuid4())


def _switched(runtime, capability, code):
    from codex_auto_resume_advanced.engine import usage
    return usage._switched_at(runtime.paths)


SEAMS = {"home": lambda runtime, capability, code: _home(runtime, capability, code),
         "stop_turn": _turn("stop_turn", "_stop"), "start_turn": _turn("start_turn", "_start"),
         "running": _running, "latest": _latest, "between": _between, "source": _source,
         "source_latest": _source_latest, "locale": _locale, "backend": _backend, "open": _open,
         "object": _object, "key": _key, "switched": _switched}



# ---------------------------------------------------------------- the continuation family (completion part 2, step 2)

class _Shadow:
    """The reference's code as a seam calls its own method on: `paths` the runtime's, every attribute the test set on
    the RustCode, the reference's default (None, or the class's own) for the rest."""

    def __init__(self, runtime, code):
        self.paths = runtime.paths
        self.__dict__.update({name: value for name, value in (code.__dict__ if code is not None else {}).items()
                              if not name.startswith("_runtime") and name != "capability"})

    def __getattr__(self, name):
        if name.startswith("__"):
            raise AttributeError(name)
        return None


def _class(capability):
    return getattr(_module(capability), CLASSES[capability])


def _codex_home(runtime, capability, code):
    found = _set(code, "_home")
    return found if found is not None else _default_home(runtime, capability)


def _session(runtime, capability, code, named):
    """The code's own `_session()`: the test's patched one, its `_open`, or a Session over `inuse.backend`."""
    from codex_auto_resume_advanced.codex import inuse, protocol
    try:
        if capability in ("goal_continuation", "marker_free_continuation"):
            # seat proxy5a2: marker_free's too - the class's own `_session` (a test patches it), proxy5a2_goal.py's
            made = _class(capability)._session(_Shadow(runtime, code))
        else:
            opened = _set(code, "_session") or _set(code, "_open")
            made = opened() if opened is not None else protocol.Session(_default_backend(__import__('types').SimpleNamespace(inuse=inuse), runtime.paths),
                                                                         capability=named)
        return _keep(runtime, made)
    except Exception as error:   # noqa: BLE001 - said as the session's own raise, or re-raised
        return _session_error(error)


def _plain_turn(turn):
    if turn is None:
        return None
    return {"turn_id": turn.turn_id, "status": turn.status, "errored": turn.errored, "completed_at": turn.completed_at,
            "final_agent": turn.final_agent, "ordinal": turn.ordinal, "kinds": dict(turn.kinds),
            "started_at": getattr(turn, "started_at", None)}


def _look(runtime, capability, code, method, *args):
    """The reference's reads of the code's Codex home, each through the code's own module (a test's patch of
    `module.Turns` is what is met)."""
    module = _module(capability)
    home = _codex_home(runtime, capability, code)
    if method == "recent":
        return plain(list(module.Turns(home).recent(args[0])))
    if method == "latest":
        return _plain_turn(module.Turns(home).latest(args[0]))
    if method == "between":
        return module.Turns(home).between(*args)
    if method == "plan_statuses":
        found = module.Turns(home).plan_statuses(args[0])
        return None if found is None else list(found)
    if method == "goal":
        goals = getattr(module, "Goals", None) or importlib.import_module(
            "codex_auto_resume_advanced.codex.goals").Goals
        found = goals(home).read(args[0])
        return None if found is None else plain(getattr(found, "status", found))
    if method == "own":
        from codex_auto_resume.codex import LocalSource
        from codex_auto_resume.domain.plughands import Widening
        source = LocalSource(home)
        source.widened = frozenset({Widening.EVERY_DESKTOP}) if args[1] else frozenset()
        return source.latest(args[0]) is not None
    if method == "children":
        lineage = getattr(module, "Lineage", None) or importlib.import_module(
            "codex_auto_resume_advanced.codex.lineage").Lineage
        return [{"thread_id": child.thread_id, "turn_id": plain(child.turn_id), "status": plain(child.status),
                 "category": plain(child.category)} for child in lineage(home).children(args[0])]
    raise AttributeError("advproxy: look %s is not forwarded" % method)


def _goal_read(runtime, capability, code, thread):
    found = _class(capability)._goal(_Shadow(runtime, code), thread)
    return None if found is None else {"goal_id": plain(found.goal_id), "status": plain(found.status)}


def _m2b(runtime, capability, code):
    return bool(_class(capability)._m2b(_Shadow(runtime, code)))


def _clock(runtime, capability, code):
    import time
    found = _set(code, "clock")
    return (found or time.time)()


def _turn_in_progress(runtime, capability, code, thread):
    return _module(capability).turn_in_progress(runtime.paths, thread)


def _app_running(runtime, capability, code):
    """usage_meter's `_app_running()` where the test set one: `is True`, as the reference's `_running`; None where it
    set none (car-adv's backend look decides then)."""
    found = _set(code, "_app_running")
    return None if found is None else found() is True


SEAMS["app_running"] = _app_running

SEAMS.update({"session": _session, "look": _look, "goal_read": _goal_read, "m2b": _m2b, "clock": _clock,
              "turn_in_progress": _turn_in_progress})

# ---------------------------------------------------------------- the codes S7.3a2 made (seat proxy3, step 2)

def _patched(module, name):
    """`module.name` where a test replaced it, else None: the reference's own function is never called here (core's
    `pwsh.run` runs PowerShell, and so a WMI create on this PC)."""
    import inspect
    found = getattr(module, name, None)
    if found is None or (inspect.isfunction(found) and found.__module__ == module.__name__
                         and found.__name__ == name):
        return None
    return found


def _pwsh_available(runtime, capability, code):
    """`pwsh.executable() is not None`, as the test patched it; an unpatched one is no PowerShell here."""
    from codex_auto_resume import pwsh
    executable = _patched(pwsh, "executable")
    return executable is not None and executable() is not None


def _pwsh_run(runtime, capability, code, script, values, timeout):
    """`pwsh.run(script, values, timeout=...)`, the test's patch of it; an unpatched one refuses (PowerShellError),
    as no PowerShell would."""
    from codex_auto_resume import pwsh
    run = _patched(pwsh, "run")
    if run is None:
        raise pwsh.PowerShellError("advproxy runs no PowerShell")
    return run(script, dict(values), timeout=timeout)


def _registry_read(runtime, capability, code, root, path, value):
    """`code._read(root, path, value) is True`, the test's reader; with none, the read refuses (OSError), as a key
    that cannot be opened - this PC's registry is never read here."""
    read = _set(code, "_read")
    if read is None:
        raise OSError("advproxy reads no registry")
    return read(root, path, value) is True


def _button_clock(runtime, capability, code):
    import time
    found = _set(code, "_clock")
    return (found or time.monotonic)()


SEAMS.update({"pwsh_available": _pwsh_available, "pwsh_run": _pwsh_run, "registry_read": _registry_read,
              "button_clock": _button_clock})

# seat proxy4a: window_anchor's world (proxy4a_worlds.py, advserve worlds_proxy4a.rs)
from .proxy4a_worlds import SEAMS as _PROXY4A_SEAMS  # noqa: E402
SEAMS.update(_PROXY4A_SEAMS)


def answer(runtime, line):
    import os
    capability = line["capability"]
    code = runtime._code.get(capability)
    try:
        found = SEAMS[line["seam"]](runtime, capability, code, *(line.get("args") or []))
    except BaseException as error:
        if os.environ.get("CODEX_AR_ENGINEPROXY_TRACE"):
            import sys
            sys.stderr.write("WORLD %s %s %s raised %r\n" % (capability, line["seam"], line.get("args"), error))
        raise
    if os.environ.get("CODEX_AR_ENGINEPROXY_TRACE"):
        import sys
        sys.stderr.write("WORLD %s %s %s -> %s\n" % (capability, line["seam"], str(line.get("args"))[:120],
                                                     str(found)[:160]))
    # what crosses the pipe is JSON: a Path a test set (`code._home = h.home.root`) as its text, as every answer
    return plain(found)

# seat proxy4b2: its seams (proxy4b2_worlds.py: the asked Codex home)
from .proxy4b2_worlds import SEAMS as _PROXY4B2_SEAMS  # noqa: E402
SEAMS.update(_PROXY4B2_SEAMS)
from .proxy4b3_worlds import SEAMS as _PROXY4B3_SEAMS  # noqa: E402 - seat proxy4b3's
SEAMS.update(_PROXY4B3_SEAMS)
from . import proxy4b4_courier as _proxy4b4  # noqa: E402,F401 - seat proxy4b4's: the courier's starts asked (p4b4_launch)
from .proxy5a_runs import SEAMS as _PROXY5A_SEAMS, MODULES as _PROXY5A_MODULES  # noqa: E402 - seat proxy5a's: the run kinds' world
SEAMS.update(_PROXY5A_SEAMS)
MODULES.update(_PROXY5A_MODULES)
from . import proxy5a3_chat as _proxy5a3  # noqa: E402 - seat proxy5a3's: the chat's and the picture channel's sessions
SEAMS["session"] = _proxy5a3.session_seam(SEAMS["session"])
RustCode.MADE.update(_proxy5a3.MADE)
RustCode.SAID.update(_proxy5a3.SAID)
# seat proxy5a3: reset_message's class `_session` a test patches (test_advanced_reset_message's MessageCase, which
# test_advanced_chat_pause runs) is the session its world opens, as reset_credit's is
SESSION_CLASSES.setdefault("reset_message", "ResetMessage")
from . import proxy5b3_resident as _proxy5b3  # noqa: E402,F401 - seat proxy5b2's: the resident's hands (p5b3_*)
from . import proxy5e_hook as _proxy5e  # noqa: E402,F401 - seat proxy5e's: the stop hook's Codex home (p5e_hook_home)
from . import proxy5e_flow as _proxy5e2  # noqa: E402,F401 - seat proxy5e2's: the shipped report flow's hands (p5e_flow)
from .proxy5f_codes import SEAMS as _PROXY5F_SEAMS  # noqa: E402 - seat proxy5f's: a hook patched with a function
SEAMS.update(_PROXY5F_SEAMS)
from .proxy5f_keepon import SEAMS as _PROXY5F2_SEAMS  # noqa: E402 - seat proxy5f2's: a replaced _send_again asked
SEAMS.update(_PROXY5F2_SEAMS)
from .proxy5f3_steer import SEAMS as _PROXY5F3_SEAMS  # noqa: E402 - seat proxy5f3's: steer_send's world asked
SEAMS.update(_PROXY5F3_SEAMS)
from .proxy5g_worlds import SEAMS as _PROXY5G_SEAMS, METHODS as _PROXY5G_METHODS  # noqa: E402 - seat proxy5g's: the withheld codes' hands
SEAMS.update(_PROXY5G_SEAMS)
RustCode.METHODS.update(_PROXY5G_METHODS)
from .proxy5k_fleet import SEAMS as _PROXY5K_SEAMS  # noqa: E402 - seat proxy5k's: fleet_view's world and file calls
SEAMS.update(_PROXY5K_SEAMS)
from .proxy5h_power import SEAMS as _PROXY5H_SEAMS, MODULES as _PROXY5H_MODULES  # noqa: E402 - seat proxy5h's: power_after_tasks' world
SEAMS.update(_PROXY5H_SEAMS)
MODULES.update(_PROXY5H_MODULES)
from . import proxy5i_open as _proxy5i_open, proxy5i_credit as _proxy5i_credit  # noqa: E402 - seat proxy5i's
SEAMS.update(_proxy5i_open.SEAMS)
MODULES["open_to_send"] = "engine.opentarget"
RustCode.SAID.update(_proxy5i_credit.SAID)
SESSION_CLASSES.update(_proxy5i_credit.SESSION_CLASSES)
