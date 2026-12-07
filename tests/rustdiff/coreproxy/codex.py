"""Seat cpcodex (TESTS-RUST-DESIGN 8 row 3b): Codex's own files read by car-codex under CODEX_AR_CORE=rust.

`codex_auto_resume.codex.LocalSource` becomes, as the package loads, a subclass of the reference's (isinstance holds, its
name and module are the reference's) whose constructor opens a car-codex `LocalSource` in car-harness (coreproxy_codex.rs,
`coreproxy.codex.open`) and whose READERS are car-codex's (`coreproxy.codex.call`, answered by car-harness codex.rs `run`,
the function the `codex.script` families diff against the tag). `codex_auto_resume.codex.chains.ChainMemory` is car-codex's
memory of split ids the same way (`coreproxy.codex.chains_open` / `chains`): a source and its memory are one Rust pair, so
what a read remembers is what the test's memory then answers. The pure readers of `codex.payload`, `codex.values` and
`codex.labels` are car-codex's functions (`coreproxy.codex.fn`, car-harness codex.rs `case`).

Each forward binds its arguments to the reference's signature first (the reference's TypeError), raises car-codex's
refusal as the reference's class (`SourceError`, `HistoryNotYet`, an `OSError`, a builtin), and never falls back: a
call car-harness does not know is `Refused` (a hollow forward is the worst outcome, the brief's rule). The source's plug
sets (`session_kinds`, `widened`, which the engine sets on the object each tick) cross with every call, as they are on
the Python object at that moment.

What is not forwarded (table.py `waits`) stays the reference's own: the private helpers a test reaches into (`_db`,
`_connect`, `_composed`, ...), which read the same files the same read-only way, and `chains.memory`, the factory of the
process's memories (each it makes is car-codex's).
"""
from __future__ import annotations

import builtins
import inspect
from pathlib import Path
import sqlite3
import sys
import threading
import time
import weakref

from . import PIPE, Refused

OPEN, CALL, ELSEWHERE, DROP = ("coreproxy.codex.open", "coreproxy.codex.call", "coreproxy.codex.elsewhere",
                               "coreproxy.codex.drop")
CHAINS_OPEN, CHAINS, FN = "coreproxy.codex.chains_open", "coreproxy.codex.chains", "coreproxy.codex.fn"
BYTES = chr(0) + "bytes"

# Every LocalSource reader car-codex answers (car-harness codex.rs `run`), and how many of its parameters the runner reads
# by place: the rest cross by name, as the reference's runner (tests/rustdiff/codexdiff.py `call`) hands them.
READERS = {
    "resolve": 1, "written": 0, "cloud_tasks": 0, "newer_than_engine": 3, "written_by": 2, "rescan_evidence": 2,
    "_eligibility": 1, "taken": 2, "_chain": 1, "_ids": 1, "turn_chain": 1, "_owner": 1, "owner_of": 1,
    "_rollout_path": 1, "latest": 1, "latest_failures": 1, "passed_over": 2, "stalled_turns": 3, "identity": 1,
    "project_key": 1, "task_facts": 1, "progress": 2, "reset_hint": 2, "marker_rows": 2, "queued_rows": 2,
    "queue_row": 3, "foreign_queued": 2, "later_turns": 3, "turn_observation": 3, "turn_progress": 2,
    "turn_item_counts": 2, "turn_markers": 3, "marker_presence": 2, "projection": 1, "activity": 1,
}
# Every forwarded name and the fault switch it answers to (car-harness coreproxy_codex.rs `fault_name`): ledger.py
# --faults sets CAR_COREPROXY_FAULT to each, and a forward no test kills is not counted held.
FAULTS = ("codex.open", *("codex.call." + name for name in READERS), "codex.chains.get", "codex.chains.extend")

_LOCK = threading.Lock()
_NEXT = {"handle": 0}
_GONE = {"sessions": [], "handles": []}


def plain(value):
    """A Python argument as car-harness reads it: a tuple, a set or any other iterable as a list, a Row as a dict, an enum
    of text or numbers as its value, a path as its text, bytes as car-machine's tagged hex."""
    if value is None or isinstance(value, (bool, int, float, str)):
        return value                       # an enum of text or numbers is written as its value (json.dumps)
    if isinstance(value, sqlite3.Row):
        value = dict(value)
    if isinstance(value, dict):
        return {str(key): plain(item) for key, item in value.items()}
    if isinstance(value, (set, frozenset)):
        return sorted((plain(item) for item in value), key=repr)
    if isinstance(value, (bytes, bytearray)):
        return {BYTES: bytes(value).hex()}
    found = getattr(value, "value", None)
    if isinstance(found, (str, int)):
        return found
    if hasattr(value, "__fspath__"):
        return str(value)
    try:
        return [plain(item) for item in value]
    except TypeError:
        return repr(value)


def back(value):
    """An answer as Python holds it: car-machine's tagged bytes as bytes."""
    if isinstance(value, dict):
        if len(value) == 1 and isinstance(value.get(BYTES), str):
            return bytes.fromhex(value[BYTES])
        return {key: back(item) for key, item in value.items()}
    if isinstance(value, list):
        return [back(item) for item in value]
    return value


def _class(name):
    for where in ("codex_auto_resume.codex.errors", "codex_auto_resume.domain.errors", "codex_auto_resume.compat.model"):
        module = sys.modules.get(where)
        found = getattr(module, name, None) if module is not None else None
        if isinstance(found, type) and issubclass(found, BaseException):
            return found
    if name == "Error":
        return sqlite3.Error
    found = getattr(builtins, name, None)
    return found if isinstance(found, type) and issubclass(found, BaseException) else None


def answer(value, call):
    """The value car-harness gave, raised as the reference's exception where it is one; Refused where car-harness does
    not know the call (never a fallback to the reference)."""
    if isinstance(value, dict) and value.get("error_code") == "not_ported":
        raise Refused("car-harness has no %s: %s" % (call, value.get("error")))
    if isinstance(value, dict) and set(value) == {"raised", "message"}:
        found = _class(value["raised"])
        if found is None:
            raise Refused("car-harness raised %s for %s, which the reference has no class for" % (value["raised"], call))
        if found is KeyError and value["message"].startswith("'") and value["message"].endswith("'"):
            raise found(value["message"][1:-1])
        raise found(value["message"]) if value["message"] else found()
    return back(value)


def _next():
    with _LOCK:
        _NEXT["handle"] += 1
        return _NEXT["handle"]


def _let_go(kind, key):
    with _LOCK:
        _GONE[kind].append(key)


def flush():
    with _LOCK:
        sessions, handles = list(_GONE["sessions"]), list(_GONE["handles"])
        _GONE["sessions"][:], _GONE["handles"][:] = [], []
    if sessions or handles:
        PIPE.request(DROP, sessions=sessions, handles=handles)


def _why(found):
    return None if found is None else tuple(found)


def _path(found):
    return None if found is None else Path(found)


# What the reference returns as a tuple, a Path or a pair, which JSON carries as a list or text.
SHAPES = {
    "_eligibility": lambda found: (_path(found[0]), _why(found[1])),
    "_chain": lambda found: (_path(found[0]), tuple(found[1]), _why(found[2])),
    "_ids": tuple,
    "turn_chain": tuple,
    "_owner": lambda found: (found[0], _why(found[1]), found[2]),
    "_rollout_path": _path,
}


def _shaped(found):
    """An entry's `shape` (failures.shape) with its form the reference's FailureForm."""
    if isinstance(found, dict):
        facts = found.get("shape")
        if isinstance(facts, dict) and isinstance(facts.get("form"), str):
            from codex_auto_resume.domain.plug import FailureForm
            found = dict(found, shape=dict(facts, form=FailureForm(facts["form"])))
        return found
    if isinstance(found, list):
        return [_shaped(each) for each in found]
    return found


def _reader(name, reference):
    signature = inspect.signature(reference)
    parameters = list(signature.parameters)[1:]
    by_place = READERS[name]

    def forwarded(self, *args, **kwargs):
        bound = signature.bind(self, *args, **kwargs)
        bound.apply_defaults()
        values = [bound.arguments[each] for each in parameters]
        keywords = {each: bound.arguments[each] for each in parameters[by_place:]}
        if name == "passed_over" and "deadline" in keywords:
            deadline = keywords.pop("deadline")
            if deadline is not None:
                keywords["deadline_in"] = deadline - time.monotonic()
        flush()
        found = PIPE.request(CALL, session=self._coreproxy_session, method=name, args=plain(values[:by_place]),
                             kwargs=plain(keywords), kinds=plain(frozenset(self.session_kinds or ())),
                             widened=plain(frozenset(self.widened or ())))
        found = answer(found, "LocalSource." + name)
        return SHAPES[name](found) if name in SHAPES else _shaped(found)

    forwarded.__name__ = forwarded.__qualname__ = name
    forwarded.__doc__ = reference.__doc__
    forwarded.__wrapped__ = reference
    forwarded.__coreproxy__ = name
    return forwarded


def _memory_handle(chains):
    handle = getattr(chains, "_coreproxy_handle", None)
    if handle is None:
        raise Refused("the core proxy carries only car-codex's own chain memory (codex.chains.ChainMemory), not %s"
                      % type(chains).__name__)
    return handle


def _bind(source, session, home, chains):
    source._coreproxy_session = session
    source.home = Path(home)
    source.chains = chains
    weakref.finalize(source, _let_go, "sessions", session)


def _install_source(reference):
    """The class that replaces the reference's `LocalSource`: its subclass, every READERS method car-codex's."""
    missing = [name for name in READERS if not callable(getattr(reference, name, None))]
    if missing:
        raise AttributeError("the reference's LocalSource has no %s: READERS is out of step" % missing)
    opening = inspect.signature(reference.__init__)

    def __init__(self, *args, **kwargs):
        bound = opening.bind(self, *args, **kwargs)
        bound.apply_defaults()
        chains = bound.arguments.get("chains")
        if chains is None:
            from codex_auto_resume.codex.chains import memory
            chains = memory()
        handle = _memory_handle(chains)
        flush()
        session = _next()
        found = answer(PIPE.request(OPEN, session=session, home=plain(bound.arguments["codex_home"]),
                                    chains=handle), "LocalSource")
        _bind(self, session, found["home"], chains)

    def elsewhere(self, codex_home):
        session = _next()
        other = object.__new__(type(self))
        found = answer(PIPE.request(ELSEWHERE, session=session, home=plain(codex_home),
                                    **{"from": self._coreproxy_session}), "LocalSource.elsewhere")
        _bind(other, session, found["home"], self.chains)
        return other

    elsewhere.__doc__ = reference.elsewhere.__doc__
    elsewhere.__wrapped__ = reference.elsewhere
    namespace = {"__init__": __init__, "elsewhere": elsewhere, "__module__": reference.__module__,
                 "__qualname__": reference.__qualname__, "__doc__": reference.__doc__, "__coreproxy__": "codex"}
    for name in READERS:
        namespace[name] = _reader(name, getattr(reference, name))
    return type(reference.__name__, (reference,), namespace)


def _install_chains(reference):
    """The class that replaces the reference's `ChainMemory`: car-codex's memory, its `get` and `extend` answered there."""
    opening = inspect.signature(reference.__init__)

    def __init__(self, *args, **kwargs):
        bound = opening.bind(self, *args, **kwargs)
        bound.apply_defaults()
        path, writable = bound.arguments.get("path"), bound.arguments.get("writable", True)
        self.path = None if path is None else Path(path)
        self.writable = writable and self.path is not None
        self._homes, self._stamp = None, None
        flush()
        self._coreproxy_handle = handle = _next()
        PIPE.request(CHAINS_OPEN, handle=handle, path=None if path is None else str(self.path),
                     writable=bool(writable))
        weakref.finalize(self, _let_go, "handles", handle)

    def method(name):
        signature = inspect.signature(getattr(reference, name))

        def forwarded(self, *args, **kwargs):
            bound = signature.bind(self, *args, **kwargs)
            bound.apply_defaults()
            fields = {"home": plain(bound.arguments["home"]), "thread_id": plain(bound.arguments["thread_id"])}
            if name == "extend":
                fields["chain"] = plain(list(bound.arguments["chain"]))
            flush()
            found = answer(PIPE.request(CHAINS, handle=self._coreproxy_handle, method=name, **fields),
                           "ChainMemory." + name)
            return tuple(found)

        forwarded.__name__ = forwarded.__qualname__ = name
        forwarded.__doc__ = getattr(reference, name).__doc__
        forwarded.__wrapped__ = getattr(reference, name)
        return forwarded

    namespace = {"__init__": __init__, "get": method("get"), "extend": method("extend"),
                 "__module__": reference.__module__, "__qualname__": reference.__qualname__,
                 "__doc__": reference.__doc__, "__coreproxy__": "codex"}
    return type(reference.__name__, (reference,), namespace)


class LocalSource:
    """The forwarder table.py names: `_install_source` makes the class from the reference's own."""
    __coreproxy_install__ = staticmethod(_install_source)


class ChainMemory:
    """The forwarder table.py names: `_install_chains` makes the class from the reference's own."""
    __coreproxy_install__ = staticmethod(_install_chains)


class Function:
    """A pure function forwarded to `coreproxy.codex.fn` by its `leaves.batch` name: the reference's arguments, bound to
    its signature, cross in its parameters' order (`arguments` makes them otherwise), and the answer comes back through
    `shaped`. Its fault switch is `codex.fn.<name>`."""

    def __init__(self, call, arguments=None, shaped=None):
        self.call, self.arguments, self.shaped = call, arguments, shaped
        self.fault = "codex.fn." + call

    def __coreproxy_install__(self, reference):
        signature = inspect.signature(reference)
        call, arguments, shaped = self.call, self.arguments, self.shaped

        def forwarded(*args, **kwargs):
            bound = signature.bind(*args, **kwargs)
            bound.apply_defaults()
            sent = arguments(bound.arguments) if arguments else [plain(each) for each in bound.arguments.values()]
            flush()
            found = answer(PIPE.request(FN, method=call, args=sent), reference.__name__)
            return shaped(found) if shaped else found

        forwarded.__name__ = reference.__name__
        forwarded.__qualname__ = reference.__qualname__
        forwarded.__module__ = reference.__module__
        forwarded.__doc__ = reference.__doc__
        forwarded.__wrapped__ = reference
        forwarded.__coreproxy__ = call
        return forwarded


def _form(found):
    """failures.shape's dict with its form the reference's FailureForm."""
    return _shaped({"shape": found})["shape"] if isinstance(found, dict) else found


# codex.payload, codex.values, codex.labels: car-codex's functions (car-harness codex.rs `case`).
detect = Function("codex.detect")
normalize = Function("codex.normalize")
admissible = Function("codex.admissible")
choose_reset = Function("codex.choose_reset")
queue_has_marker = Function("codex.queue_has_marker")
epoch = Function("codex.epoch")
json_value = Function("codex.json")
turn_status = Function("codex.turn_status")
label = Function("codex.label")
error_shape = Function("codex.error_shape", shaped=_form)

FUNCTIONS = (detect, normalize, admissible, choose_reset, queue_has_marker, epoch, json_value, turn_status, label,
             error_shape)
FAULTS += tuple(each.fault for each in FUNCTIONS)
