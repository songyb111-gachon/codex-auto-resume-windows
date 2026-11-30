"""The forwarders of seat proxy5c (proxy completion part 5, the accounts and the auto-switch): the saved accounts, Codex's
sign-in file, the switch and the account's pure readings as car-adv's, through advserve's `p5c` call
(examples/advserve/ops_proxy5c.rs), each with the reference's signature.

    profiles        Profiles                      (car_adv::profiles::Profiles over an asked Host)
    codex.authfile  store_mode, usable, check, read, write_atomic, replace, own_folder, confined, remove_tree, sweep,
                    Scratch                       (car_adv::codex::authfile)
    codex.swap      read_profile, switch, recover, unwind, save_current, has_room, engines_gone, read_answer, known
                    (car_adv::codex::swap over an asked World)
    codex.account   parse, identity, digest, mask, plan_word   (car_adv::codex::account)
    win.dpapi       protect, unprotect            (the harness's stand-in seal, keyed by the test's ENTROPY: never DPAPI)

What car-adv asks back is answered here with the test's own object (its `seal=`, `open_=`, `lock=`, `clock=`, a
`session_for`, `restart`, `read_real` it handed) or with the reference's seam as the test has it patched
(`swap._inventory`, `swap._app_running`, `swap._clock`, `swap._sleep`, `authfile._PRIVATE`, `authfile.sweep`,
`profiles._seal`, `profiles._mutex`). A seam the test did not patch that would reach this PC is refused: no process row
is read (None: cannot be read), the app counts as running (unknown), no access list is changed outside the run's temp
tree, no Codex is started, no account is read on a real home, and no Codex app is closed (HELD).
"""
from __future__ import annotations

import builtins
from contextlib import contextmanager
import inspect
import os
from pathlib import Path
import sys
import tempfile
import time

from .pipe import PIPE, plain

PACKAGE = "codex_auto_resume_advanced."


def _module(name):
    import importlib
    return importlib.import_module(PACKAGE + name)


def _reference(module, name):
    found = getattr(_module(module), name)
    return getattr(found, "__advproxy_reference__", None) or found


def _own(module, name, *originals):
    """Whether `module.name` is still the reference's own (its def, or one of `originals`) - else the test's patch."""
    found = getattr(module, name, None)
    if any(found is each for each in originals):
        return True
    reference = getattr(found, "__advproxy_reference__", None)
    if reference is not None:
        return True
    return inspect.isfunction(found) and found.__module__ == module.__name__ and found.__name__ == name


def _exception(name, message=""):
    """The reference's own class of `name` (profiles', authfile's, dpapi's, credentials') or a builtin one."""
    for where in ("profiles", "codex.authfile", "win.dpapi", "credentials"):
        found = getattr(sys.modules.get(PACKAGE + where), name, None)
        if isinstance(found, type) and issubclass(found, BaseException):
            return found(message) if message else found()
    found = getattr(builtins, name, None)
    if isinstance(found, type) and issubclass(found, BaseException):
        return found(message) if message else found()
    return RuntimeError("%s: %s" % (name, message))


def _faults():
    """What the test patched to raise for car-adv to meet: `os.replace` (authfile's, the saved accounts' renames)."""
    found = {}
    effect = getattr(os.replace, "side_effect", None)
    if isinstance(effect, type) and issubclass(effect, BaseException):
        effect = effect()
    if isinstance(effect, BaseException):
        found["replace"] = {"class": type(effect).__name__, "errno": getattr(effect, "errno", None),
                            "message": str(effect)}
    return found


def _under_temp(directory) -> bool:
    try:
        root = Path(tempfile.gettempdir()).resolve()
        return Path(directory).resolve().is_relative_to(root)
    except (OSError, ValueError):
        return False


def _private(directory):
    """`authfile.private(directory)`: the test's patch of `_PRIVATE` answers (never raising, as `private`); unpatched,
    car-adv's own private access list - only for a folder of the run's temp tree."""
    authfile = _module("codex.authfile")
    if not _own(authfile, "_PRIVATE", getattr(authfile, "_private_dacl", None)):
        try:
            return {"value": bool(authfile._PRIVATE(directory))}
        except Exception:
            return {"value": False}
    return {"own": _under_temp(directory)} if _under_temp(directory) else {"value": False}


def _bytes(value):
    return bytes(value) if isinstance(value, list) else value


def _data(value):
    return list(value) if isinstance(value, (bytes, bytearray)) else None


def _text(value):
    return None if value is None else str(value)


class _World:
    """The world of codex/swap.py car-adv asks (the module's seams as the test patched them), and the hands a test
    handed: `session_for`, `restart`, `read_real` (attributes read at each ask)."""

    def raised(self, reply):
        return _exception(reply.get("raised"), reply.get("message") or "")

    # ------------------------------------------------------------ the world (codex/swap.py's seams)
    def _inventory(self, _line):
        swap = _module("codex.swap")
        if _own(swap, "_inventory"):
            return None                                  # this PC's processes are never read here
        return swap._inventory()

    def _own(self, _line):
        from codex_auto_resume.codex import pairing
        with pairing._OWN_LOCK:
            return [mark[0] for mark in pairing._OWN]

    def _app_running(self, _line):
        swap = _module("codex.swap")
        if _own(swap, "_app_running"):
            return None                                  # unknown: running
        return bool(swap._app_running())

    def _monotonic(self, _line):
        return float(_module("codex.swap")._clock())

    def _sleep(self, line):
        _module("codex.swap")._sleep(line["seconds"])

    def _private(self, line):
        return _private(line["directory"])

    # ------------------------------------------------------------ the hands handed
    def _session_open(self, line):
        if self.session_for is None:
            raise OSError("advproxy starts no Codex")
        opened = getattr(self, "open", None)
        if opened is None:
            opened = self.open = {}
        made = self.session_for(Path(line["home"]) if line.get("home") is not None else None)
        session = made.__enter__()
        number = max(self.open, default=0) + 1
        self.open[number] = [made, session, None]
        return number

    def _session_call(self, line):
        kept = self.open[line["number"]]
        try:
            return kept[1].call(line["method"], line["params"])
        except BaseException as error:
            kept[2] = error
            raise

    def _session_exit(self, line):
        made, _session, error = self.open.pop(line["number"])
        if error is not None:
            made.__exit__(type(error), error, error.__traceback__)
        else:
            made.__exit__(None, None, None)

    def _read_real(self, _line):
        if self.read_real is None:
            return _reference("codex.account", "parse")(None)      # no account is read on a real home here
        return self.read_real()

    def _restart(self, line):
        token = line["token"]
        if self.restart is None:
            return None                                  # no Codex app is closed here: HELD

        def between():
            PIPE.request(self.number, "p5c", method="between", token=token, faults=_faults())
        found = self.restart(between)
        if found is None:
            return None
        outcome, how = found
        return [outcome, how]


class _Asked(_World):
    """The test's side of one call."""

    def __init__(self, session_for=None, restart=None, read_real=None):
        self.session_for, self.restart, self.read_real = session_for, restart, read_real
        self.open = {}
        self.number = PIPE.session(self)

    def handed(self):
        return {"session_for": self.session_for is not None, "restart": self.restart is not None,
                "read_real": self.read_real is not None}

    def answer(self, line):
        return plain(getattr(self, "_" + line["name"])(line))


def _call(method, *arguments, asked=None, store=None, **fields):
    asked = asked or _Asked()
    return PIPE.request(asked.number, "p5c", method=method, asker=asked.number, handed=asked.handed(),
                        store=store, faults=_faults(), args=[plain(each) for each in arguments], **fields)


# ------------------------------------------------------------------ profiles.Profiles

class Profiles:
    """car-adv's saved accounts under `home`, with the reference's constructor; `seal`, `open_`, `clock` and `lock`
    are the test's (asked), else the reference's defaults as patched - the seal then the harness's stand-in."""

    def __init__(self, home, *, seal=None, open_=None, clock=None, lock=None):
        profiles = _module("profiles")
        self.directory = Path(home) / profiles.FOLDER
        self._seal = seal or (lambda data: _module("profiles")._seal(data))
        self._open = open_ or (lambda blob: _module("profiles")._open(blob))
        self._clock = clock or time.time
        self._lock = lock or (lambda directory, seconds: _module("profiles")._mutex(directory, seconds))
        self._held = {}
        self._session = PIPE.session(self)
        self._p5c("new", str(home))

    def _p5c(self, method, *arguments):
        return _call("profiles." + method, *arguments, store=self._session)

    # ------------------------------------------------------------ what car-adv asks back
    def answer(self, line):
        name = line["name"]
        if name == "seal":
            return list(self._seal(bytes(line["data"])))
        if name == "open":
            return list(self._open(bytes(line["data"])))
        if name == "clock":
            return plain(self._clock())
        if name == "lock":
            held = self._lock(Path(line["directory"]), line["seconds"])
            held.__enter__()
            number = len(self._held) + 1
            while number in self._held:
                number += 1
            self._held[number] = held
            return number
        if name == "unlock":
            held = self._held.pop(line["held"], None)
            if held is not None:
                held.__exit__(None, None, None)
            return None
        if name == "private":
            return _private(line["directory"])
        if name == "sweep":
            authfile = _module("codex.authfile")
            if _own(authfile, "sweep"):
                return {"own": True}
            authfile.sweep(Path(line["directory"]), _path(line.get("codex_home")), stale=0)
            return {"own": False}
        if name == "unwind":
            return bool(_module("codex.swap").unwind(self, _path(line.get("codex_home"))))
        raise KeyError(name)

    def raised(self, reply):
        return _exception(reply.get("raised"), reply.get("message") or "")

    # ------------------------------------------------------------ the reference's methods
    @contextmanager
    def locked(self, seconds=None):
        seconds = _module("profiles").LOCK_SECONDS if seconds is None else seconds
        number = self._p5c("lock", seconds)
        try:
            yield
        finally:
            self._p5c("unlock", number)

    def ids(self) -> list:
        return list(self._p5c("ids"))

    def get(self, profile_id) -> dict:
        found = dict(self._p5c("get", profile_id))
        found["auth"] = _bytes(found.get("auth"))
        return found

    def find(self, email):
        return self._p5c("find", email)

    def save(self, data, email, plan) -> str:
        return self._p5c("save", _data(data), email, plan)

    def update(self, profile_id, **fields) -> None:
        if "auth" in fields:
            fields["auth"] = _data(fields["auth"]) if isinstance(fields["auth"], (bytes, bytearray)) else fields["auth"]
        self._p5c("update", profile_id, fields)

    def delete(self, profile_id) -> bool:
        return bool(self._p5c("delete", profile_id))

    def delete_all(self, codex_home=None) -> int:
        return self._p5c("delete_all", _text(codex_home))

    def state(self, found, now=None) -> str:
        return self._p5c("state", found, now)

    def view(self) -> list:
        return list(self._p5c("view"))

    def read_now_at(self):
        return self._p5c("read_now_at")

    def note_read_now(self, at) -> None:
        self._p5c("note_read_now", at)

    def intent(self):
        return self._p5c("intent")

    def begin(self, source, target, step="swap", tries=0, *, put_in=None, previous=None, to_email=None) -> None:
        self._p5c("begin", source, target, step, tries, put_in, previous, to_email)

    def end(self) -> None:
        self._p5c("end")

    def last_switch_at(self):
        return self._p5c("last_switch_at")

    def attempts(self):
        return self._p5c("attempts")

    def note_attempts(self, times) -> None:
        self._p5c("note_attempts", [int(value) for value in times])

    def mark_switched(self, email) -> None:
        email.lower()                                    # the reference's AttributeError for one that is no text
        self._p5c("mark_switched", email)

    def switched_to(self, identity, after) -> bool:
        return bool(self._p5c("switched_to", identity, after))


def _path(value):
    return None if value is None else Path(value)


def _store(store):
    """The session of a forwarded Profiles, else None (a store of the test's own goes to the reference)."""
    return store._session if isinstance(store, Profiles) else None


# ------------------------------------------------------------------ codex.authfile

def authfile_store_mode(codex_home):
    return _call("authfile.store_mode", _text(codex_home))


def authfile_usable(codex_home) -> str:
    return _call("authfile.usable", _text(codex_home))


def authfile_check(data) -> bytes:
    return bytes(_call("authfile.check", _data(data)))


def authfile_read(codex_home) -> bytes:
    return bytes(_call("authfile.read", _text(codex_home)))


def authfile_write_atomic(path, data) -> None:
    _call("authfile.write_atomic", _text(path), _data(data))


def authfile_replace(codex_home, data) -> None:
    _call("authfile.replace", _text(codex_home), _data(data))


def authfile_own_folder(directory) -> None:
    _call("authfile.own_folder", _text(directory))


def authfile_confined(directory) -> bool:
    return bool(_call("authfile.confined", _text(directory)))


def authfile_remove_tree(path) -> bool:
    return bool(_call("authfile.remove_tree", _text(path)))


def authfile_sweep(directory, codex_home=None, *, now=None, stale=None) -> tuple:
    stale = _module("codex.authfile").SCRATCH_STALE if stale is None else stale
    return tuple(_call("authfile.sweep", _text(directory), _text(codex_home), now, stale))


class Scratch:
    """car-adv's scratch Codex home (authfile.Scratch), the reference's shape: `path`, `after`, `removed`."""

    def __init__(self, root, data=None):
        self.root = Path(root)
        self.data = data
        self.path = None
        self.after = None
        self.removed = None
        self._session = PIPE.session(self)

    def answer(self, line):
        raise KeyError(line["name"])

    def __enter__(self):
        found = _call("authfile.scratch.enter", str(self.root), _data(self.data) if self.data is not None else None,
                      scratch=self._session)
        self.path = Path(found)
        return self.path

    def __exit__(self, *_exc):
        found = _call("authfile.scratch.exit", scratch=self._session)
        self.after = _bytes(found.get("after"))
        self.removed = found.get("removed")
        return False


# ------------------------------------------------------------------ codex.swap

def _swap(name):
    return _reference("codex.swap", name)


def swap_read_profile(paths, store, profile_id, *, session_for=None, now=None) -> dict:
    if _store(store) is None:
        return _swap("read_profile")(paths, store, profile_id, session_for=session_for, now=now)
    return dict(_call("swap.read_profile", profile_id, now, asked=_Asked(session_for=session_for),
                      store=_store(store)))


def swap_switch(paths, store, codex_home, target_id, *, restart=None, read_real=None, now=None) -> str:
    if _store(store) is None:
        return _swap("switch")(paths, store, codex_home, target_id, restart=restart, read_real=read_real, now=now)
    return _call("swap.switch", str(codex_home), target_id, now, asked=_Asked(restart=restart, read_real=read_real),
                 store=_store(store))


def swap_recover(paths, store, codex_home, *, read_real=None, restart=None):
    if _store(store) is None:
        return _swap("recover")(paths, store, codex_home, read_real=read_real, restart=restart)
    return _call("swap.recover", str(codex_home), asked=_Asked(restart=restart, read_real=read_real),
                 store=_store(store))


def swap_unwind(store, codex_home) -> bool:
    if _store(store) is None:
        return _swap("unwind")(store, codex_home)
    return bool(_call("swap.unwind", _text(codex_home), store=_store(store)))


def swap_save_current(paths, store, codex_home, *, read_real=None):
    if _store(store) is None:
        return _swap("save_current")(paths, store, codex_home, read_real=read_real)
    return _call("swap.save_current", str(codex_home), asked=_Asked(read_real=read_real), store=_store(store))


def swap_has_room(found) -> bool:
    return bool(_call("swap.has_room", found))


def swap_engines_gone(seconds=None) -> bool:
    seconds = _module("codex.swap").ENGINES_SETTLE if seconds is None else seconds
    return bool(_call("swap.engines_gone", seconds))


def swap_read_answer(read_real, tries=None):
    tries = _module("codex.swap").AFTER_TRIES if tries is None else tries
    return _call("swap.read_answer", tries, asked=_Asked(read_real=read_real))


def swap_known(found) -> bool:
    return bool(_call("swap.known", found))


# ------------------------------------------------------------------ codex.account (its pure readings)

def account_parse(reply) -> dict:
    return dict(_call("account.parse", reply))


def account_identity(found):
    return _call("account.identity", found)


def account_digest(text, salt):
    return _call("account.digest", text, salt)


def account_mask(email):
    return _call("account.mask", email)


def account_plan_word(value):
    return _call("account.plan_word", value)


# ------------------------------------------------------------------ win.dpapi: the harness's stand-in

def _entropy():
    return list(_module("win.dpapi").ENTROPY)


def dpapi_protect(data) -> bytes:
    if not isinstance(data, (bytes, bytearray)):
        raise TypeError("bytes")
    return bytes(_call("dpapi.protect", list(data), _entropy()))


def dpapi_unprotect(blob) -> bytes:
    if not isinstance(blob, (bytes, bytearray)):
        raise TypeError("bytes")
    return bytes(_call("dpapi.unprotect", list(blob), _entropy()))


# ------------------------------------------------------------------ engine.autoswitch

class _Errand:
    """tend's errand, car-adv's settle when run."""

    def __init__(self, code):
        self.code = code

    def run(self, guard):
        try:
            return self.code._p5c("settle")
        except Exception:
            return None


class AutoSwitch(_World):
    """car-adv's account_auto_switch code (engine::autoswitch::AutoSwitch), with the reference's constructor: what it
    asks back is this object's as it stands at the ask - its store (a forwarded Profiles, or one made of `paths.home`
    as the reference makes it), `_home` (else `inuse.home(paths)`), `_session_for`, `_restart` (none: nothing is
    closed), `_read_real` (none: no account read on a real home), `_idle` (none: nobody away), `_busy` (none: busy),
    `_scoped` (`bind`, or set), and the views a look is handed."""

    CAPABILITY = "account_auto_switch"

    def __init__(self, paths, *, store=None, session_for=None, restart=None, read_real=None, idle=None, busy=None,
                 home=None):
        self.paths = paths
        self._scoped = None
        self._saved, self._session_for, self._restart, self._read_real = store, session_for, restart, read_real
        self._idle = idle
        self._busy = busy
        self._home = home
        self._views = {}
        self._session = PIPE.session(self)
        if isinstance(store, Profiles):
            directory = store.directory
        elif store is not None:
            # seat proxy5c2: a stand-in store of the test's own: its folder is what the look sweeps; what it keeps is
            # asked of it (`_replaced`'s store.*)
            directory = getattr(store, "directory", None)
        elif getattr(paths, "home", None) is not None:
            directory = Path(paths.home) / _module("profiles").FOLDER
        else:
            directory = None
        PIPE.request(self._session, "p5c", method="autoswitch.new", code=self._session, faults=_faults(),
                     directory=_text(directory), args=[])

    def _p5c(self, method, *arguments, view=None):
        return PIPE.request(self._session, "p5c", method="autoswitch." + method, code=self._session,
                            faults=_faults(), view=view, replaced=self._replaced(),
                            args=[plain(each) for each in arguments])

    # seat proxy5c2: the methods of this class and the swap functions a test replaced (`patch.object(AutoSwitch,
    # "waiting", ...)`, `patch.object(swap, "switch", ...)`): car-adv's look asks each of them here by name
    _METHODS = {"waiting": "waiting", "_why_not": "why_not", "choose": "choose"}

    def _replaced(self):
        found = [name for attribute, name in self._METHODS.items()
                 if getattr(getattr(type(self), attribute, None), "__qualname__", None) != "AutoSwitch." + attribute]
        swap = _module("codex.swap")
        found += ["swap." + name for name in ("recover", "switch") if not _own(swap, name)]
        if self._saved is not None and not isinstance(self._saved, Profiles):
            found += ["store.intent", "store.attempts", "store.note_attempts"]
        return found

    def _replacement(self, line):
        method, args = line["method"], list(line.get("args") or [])
        view = getattr(self, "_looking", None)
        if method == "waiting":
            return type(self).waiting(self, view, args[0])
        if method == "why_not":
            return type(self)._why_not(self, view, args[0])
        if method == "choose":
            return type(self).choose(self, self.store(), args[0])
        if method == "store.intent":
            return self.store().intent()
        if method == "store.attempts":
            return self.store().attempts()
        if method == "store.note_attempts":
            return self.store().note_attempts(args[0])
        swap = _module("codex.swap")
        if method == "swap.recover":
            return swap.recover(self.paths, self.store(), self.home(), read_real=self._read_real, restart=None)
        if method == "swap.switch":
            return swap.switch(self.paths, self.store(), self.home(), args[0], restart=None,
                               read_real=self._read_real, now=args[1])
        raise AttributeError(method)

    def _view_id(self, view):
        number = len(self._views) + 1
        self._views[number] = view
        return number

    # ------------------------------------------------------------ what car-adv asks back
    def answer(self, line):
        kind = line.get("ask")
        if kind == "standin":
            return plain(getattr(self._scoped, line["method"])(*(line.get("args") or [])))
        if kind == "view":
            found = getattr(self._views[line["view"]], line["method"])
            found = found(*(line.get("args") or [])) if callable(found) else found
            return {"value": plain(found)}
        name = line["name"]
        if name == "replaced":
            return plain(self._replacement(line))
        if name in ("seal", "open", "clock", "lock", "unlock", "sweep", "unwind"):
            return self.store().answer(line)
        if name == "home":
            return str(self.home())
        if name == "idle":
            if self._idle is None:
                return None                              # this PC's idle time is never read here: in use
            return plain(self._idle())
        if name == "busy":
            if self._busy is None:
                return True                              # core's store and processes are never read here: busy
            return plain(self._busy())
        if name == "read_real":
            if self._read_real is None:
                return plain(_reference("codex.account", "parse")(None))
            return plain(self._read_real())
        if name == "restart":
            return plain(_World._restart(_Hands(self._restart, self._session), line))
        return plain(getattr(_World, "_" + name)(_Hands(self._session_for, self._session, self), line))

    # ------------------------------------------------------------ the reference's seams and methods
    def bind(self, scoped):
        self._scoped = scoped

    def store(self):
        if self._saved is None:
            self._saved = _module("profiles").Profiles(self.paths.home)
        return self._saved

    def home(self):
        if self._home is None:
            return _module("codex.inuse").home(self.paths)
        return self._home

    def look(self, view, now):
        self._looking = view
        try:
            self._p5c("look", now, view=self._view_id(view))
        finally:
            self._looking = None
        return None

    def waiting(self, view, now):
        return self._p5c("waiting", now, view=self._view_id(view))

    def _why_not(self, view, found):
        return self._p5c("why_not", found, view=self._view_id(view))

    def _not_finished(self, target):
        self._p5c("not_finished", target)

    def settle(self):
        self._p5c("settle")
        return None

    def schedule(self, record, eligible_at):
        from .proxy4a_codes import _said
        return _said(self._p5c("schedule", record, eligible_at))

    def tend(self, view):
        from .proxy4a_codes import _said
        found = self._p5c("tend", view=self._view_id(view) if view is not None else None)
        if isinstance(found, dict) and found.get("errand"):
            return _Errand(self)
        return _said(found)

    def notice(self):
        return self._p5c("notice")

    def put_in(self, target, now, *, manual=False):
        outcome, closed = self._p5c("put_in", target, now, manual)
        return outcome, list(closed)

    def choose(self, store, now):
        return self._p5c("choose", now)


class _Hands(_World):
    """One of an AutoSwitch's hands answered as `_World` answers a call's (its session_for or restart), the sessions it
    opened kept on the code."""

    def __init__(self, hand, number, code=None):
        self.session_for = self.restart = hand
        self.number = number
        self._code = code
        self.read_real = None

    @property
    def open(self):
        return self._code.__dict__.setdefault("_opened", {}) if self._code is not None else {}

    @open.setter
    def open(self, value):
        if self._code is not None:
            self._code.__dict__["_opened"] = value


def autoswitch_best(candidates):
    return _call("autoswitch.best", [list(each) for each in candidates])


# ------------------------------------------------------------------ codex.restart

class _RestartAsked(_World):
    """The test's side of one `restart` or `busy`: its hands, its between, its store and source (or core's, opened on
    this side over the test's paths)."""

    def __init__(self, paths=None, hands=None, between=None, store=None, source=None):
        self.paths, self.hands, self.between, self.store, self.source = paths, hands, between, store, source
        self.session_for = self.restart = self.read_real = None
        self.number = PIPE.session(self)

    def handed(self):
        return {"hands": self.hands is not None, "between": self.between is not None}

    def answer(self, line):
        name = line["name"]
        if name.startswith("hands_"):
            method = name[len("hands_"):]
            arguments = [line[key] for key in ("pid", "created", "link", "seconds") if key in line]
            return plain(getattr(self.hands, method)(*arguments))
        if name == "between_call":
            try:
                self.between()
            except Exception:
                pass                                     # whatever `between` raises, the app is started
            return None
        if name == "busy_pending":
            return plain(self._store().pending())
        if name == "busy_status":
            return plain(self._store().watcher_status())
        if name == "busy_activity":
            return plain(self._source().activity((), line["now"], booted=line.get("booted")))
        return plain(getattr(self, "_" + name)(line))

    def _store(self):
        if self.store is not None:
            return self.store
        from codex_auto_resume.store import Store
        found = Store(self.paths.state_dir)
        self.__dict__.setdefault("_opened", []).append(found)
        return found

    def _source(self):
        if self.source is not None:
            return self.source
        from codex_auto_resume.codex import LocalSource
        return LocalSource(Path(_module("codex.inuse").home(self.paths)))

    def close(self):
        for each in self.__dict__.pop("_opened", []):
            try:
                each.close()
            except Exception:
                pass


def restart_restart(paths, *, hands=None, between=None) -> tuple:
    asked = _RestartAsked(paths, hands=hands, between=between)
    outcome, how = PIPE.request(asked.number, "p5c", method="restart.restart", asker=asked.number,
                                handed=asked.handed(), faults=_faults(), args=[])
    return outcome, how


def restart_busy(paths, *, source=None, store=None, now=None, usage_waiting_ok=False) -> tuple:
    asked = _RestartAsked(paths, store=store, source=source)
    try:
        found = PIPE.request(asked.number, "p5c", method="restart.busy", asker=asked.number, handed=asked.handed(),
                             faults=_faults(), args=[time.time() if now is None else now, bool(usage_waiting_ok)])
    finally:
        asked.close()
    return tuple(found)


# ------------------------------------------------------------------ control.autoswitch

def card_in_use(rows):
    return _call("card.in_use", rows)


class _ReadingView(dict):
    """`control.autoswitch._READING` (seat proxy5c2): Read usage's memory per installation home. What the reference's
    own `read` keeps (a test that hands its own store or start) is kept here as the reference keeps it; a home it never
    read is car-adv's - the bridge's `advanced-accounts-read` reads and its job ends there (advserve `p5c`
    card.reading, car-adv's test seam `reading_of`). `pop` lets go of both."""

    def _rust(self, home):
        return _call("card.reading", str(home))

    def __getitem__(self, home):
        if dict.__contains__(self, home):
            return dict.__getitem__(self, home)
        found = self._rust(home)
        if found is None:
            raise KeyError(home)
        return found

    def get(self, home, default=None):
        try:
            return self[home]
        except KeyError:
            return default

    def __contains__(self, home):
        return dict.__contains__(self, home) or self._rust(home) is not None

    def pop(self, home, *default):
        rust = _call("card.forget_reading", str(home))
        if dict.__contains__(self, home):
            return dict.pop(self, home)
        if rust is not None:
            return rust
        if default:
            return default[0]
        raise KeyError(home)


READING_VIEW = _ReadingView()


def _read_all(runtime, capability, code, home):
    """Read usage's `read_all` as the test has it, for car-adv's job (its test seam `install_read_all`): unpatched -
    {"patched": False}, car-adv's own reads; patched, the test's own run with the reference's arguments and what it
    ended with (a raise is UNKNOWN, as the reference's thread keeps it)."""
    accounts = _module("control.autoswitch")
    if _own(accounts, "read_all"):
        return {"patched": False}
    try:
        ended = accounts.read_all(runtime.paths, accounts._saved(runtime), Path(home))
    except Exception:
        ended = accounts.UNKNOWN
    return {"patched": True, "ended": ended if isinstance(ended, str) else None}


# ------------------------------------------------------------------ account_switch's asked world (worlds.py SEAMS)

def _set(code, name):
    """What the test set on the runtime's code (`code._read = ...`), else None."""
    return None if code is None else vars(code).get(name)


def _account_read(runtime, capability, code):
    """`code._read(paths)` the test set; none set reads nothing (no answer): no account is read on a real home."""
    read = _set(code, "_read")
    if read is None:
        return _reference("codex.account", "parse")(None)
    return read(runtime.paths)


def _account_secrets(runtime, capability, code, op, *arguments):
    """The salt's store: `code._secrets` the test set, else the runtime's `arming.secrets` it set; none refuses as
    Credential Manager would not be reached (SecretError)."""
    secrets = _set(code, "_secrets")
    if secrets is None:
        secrets = getattr(getattr(runtime, "arming", None), "secrets", None)
    if secrets is None:
        raise _exception("SecretError", "advproxy reaches no Credential Manager")
    return getattr(secrets, op)(*arguments)


def _account_hold(runtime, capability, code, keys, now):
    hold = _set(code, "_hold")
    if hold is None:
        return {"patched": False}
    return {"patched": True, "value": hold(runtime.paths, list(keys), now)}


def _account_ours(runtime, capability, code, text, after):
    ours = _set(code, "_ours")
    if ours is None:
        ours = _reference("engine.account", "_switched_by_us")
    try:
        return ours(runtime.paths, text, after) is True
    except Exception:
        return False


def _register():
    from . import worlds
    worlds.SEAMS.setdefault("p5c_account_read", _account_read)
    worlds.SEAMS.setdefault("p5c_account_secrets", _account_secrets)
    worlds.SEAMS.setdefault("p5c_account_hold", _account_hold)
    worlds.SEAMS.setdefault("p5c_account_ours", _account_ours)
    worlds.SEAMS.setdefault("p5c_read_all", _read_all)


_register()


# ------------------------------------------------------------------ control.account: the account card

class _CardAsked(_World):
    """The test's side of one account card call: its `reader`, `run` and `start`, core's busy and restart as patched."""

    def __init__(self, runtime, reader=None, run=None, start=None, restart_run=None):
        self.runtime, self.reader, self.run, self.start, self.restart_run = runtime, reader, run, start, restart_run
        self.session_for = self.restart = self.read_real = None
        self.number = PIPE.session(self)

    def answer(self, line):
        name = line["name"]
        paths = self.runtime.paths
        if name == "card_read":
            if self.reader is None:
                return plain(_reference("codex.account", "parse")(None))   # no account is read on a real home
            return plain(self.reader(paths))
        if name == "card_switch_run":
            if self.run is None:
                return _module("codex.account").FAILED                       # Codex's own sign-in is never run here
            return plain(self.run(paths))
        if name == "card_busy":
            return plain(list(_module("codex.restart").busy(paths)))
        if name == "card_restart_run":
            work = self.restart_run or _module("codex.restart").restart
            outcome, how = work(paths)
            return [plain(outcome), plain(how)]
        if name == "card_start":
            if self.start is None:
                return False                                                # no thread of the product's here
            number = line["job"]

            def target():
                PIPE.request(self.number, "p5c", method="card_account.job", asker=self.number, faults=_faults(),
                             args=[number])
            self.start(target)
            return True
        return plain(getattr(self, "_" + name)(line))


def _card(method, runtime, *arguments, **hands):
    asked = _CardAsked(runtime, **hands)
    return PIPE.request(runtime._session, "p5c", method="card_account." + method, asker=asked.number,
                        faults=_faults(), args=[plain(each) for each in arguments])


def _rust_runtime(runtime) -> bool:
    from .runtime import Runtime
    return isinstance(runtime, Runtime)


def card_view(runtime, *, reader=None) -> dict:
    if not _rust_runtime(runtime):
        return _reference("control.account", "view")(runtime, reader=reader)
    return dict(_card("view", runtime, reader=reader))


def card_switch(runtime, *, start=None, run=None, reader=None) -> dict:
    if not _rust_runtime(runtime):
        return _reference("control.account", "switch")(runtime, start=start, run=run, reader=reader)
    return dict(_card("switch", runtime, reader=reader, run=run, start=start))


def card_restart(runtime, argument, *, start=None, run=None) -> dict:
    if not _rust_runtime(runtime):
        return _reference("control.account", "restart")(runtime, argument, start=start, run=run)
    return dict(_card("restart", runtime, argument if isinstance(argument, dict) else None, start=start,
                      restart_run=run))


def card_offered(runtime) -> bool:
    if not _rust_runtime(runtime):
        return _reference("control.account", "offered")(runtime)
    return bool(_card("offered", runtime))


def card_failed(runtime) -> bool:
    if not _rust_runtime(runtime):
        return _reference("control.account", "failed")(runtime)
    return bool(_card("failed", runtime))


def card_switching(runtime):
    if not _rust_runtime(runtime):
        return _reference("control.account", "switching")(runtime)
    return _card("switching", runtime)


def card_restarting(runtime):
    if not _rust_runtime(runtime):
        return _reference("control.account", "restarting")(runtime)
    return _card("restarting", runtime)
