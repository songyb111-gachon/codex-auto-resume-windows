"""Seat proxy5g: the hands of the four codes withheld before - wake_for_reset, idle_update_check, crash_restart,
usage_analytics - asked of the test (advserve ops_proxy5g.rs), for the runtime's code (`runtime._code_of(...)`, a
RustCode) and for a code a test makes itself (proxy5g_codes.py) alike: each seam reads what the test set on the code
as the reference's own code reads it off itself.

A hand the test set none of answers UNSET, and car-adv then uses refused.rs's refusing hand: nothing here ever sets a
waitable timer, reads a power setting or the registry, opens a named event, starts a process or a thread of its own,
or names a Codex home of this PC.

    p5g_timer     `code._timer`'s `due`, `set(at)`, `cancel()`, `allowed()`
    p5g_start     `code._start(target)`, the target a callable that runs car-adv's back (`target.run`)
    p5g_stop      `code._stop`'s `hold()`, `signalled()`, `wait(seconds)`
    p5g_notify    `code._notify(paths)`
    p5g_run       `code._run(script, home)`, else the module's `run_check` as the test has it: patched, called with
                  `said`; the module's own (car-adv's): car-adv's run_check over the hands below
    p5g_managed   `code._managed()`; none set: UNSET (the registry is never read)
    p5g_installed `code._installed()`, else the module's `_installed_version()` (core's config.version)
    p5g_log       `code._log(line)`, else the module's `_log_line(line)` (core's logbook)
    p5g_exe       `pwsh.executable()` as the test patched it; unpatched: no PowerShell
    p5g_environ   `dict(os.environ)`
    p5g_popen     `subprocess.Popen(...)` as the test patched it, as the reference calls it; unpatched: not started
    p5g_communicate, p5g_leave   that process's `communicate(timeout=...)`; left to finish on a daemon thread
    p5g_homes, p5g_source, p5g_project, p5g_clock, p5g_local    usage_analytics' `_homes()`, `_source(home)` and its
                  `project_key(thread)`, `_clock()`, `_local(seconds)`
    p5g_kernel, p5g_power   win/waketimer's kernel32 and powrprof calls on the test's `kernel` and `power`, made as the
                  reference makes them through ctypes
"""
from __future__ import annotations

import os
from pathlib import Path
import sys

from .pipe import PIPE, plain

UNSET = {"__unset__": True}
UPDATECHECK = "codex_auto_resume_advanced.engine.updatecheck"
WAKETIMER = "codex_auto_resume_advanced.win.waketimer"


def _set(code, name):
    return code.__dict__.get(name) if code is not None else None


def _kept(owner, name):
    return owner.__dict__.setdefault(name, {})


def _keep(owner, name, found) -> int:
    kept = _kept(owner, name)
    number = len(kept) + 1
    while number in kept:
        number += 1
    kept[number] = found
    return number


class _Target:
    """The target car-adv handed a `start`: called, it runs car-adv's back (nested in whatever call is going on)."""

    __slots__ = ("session", "number")

    def __init__(self, session, number):
        self.session, self.number = session, number

    def __call__(self):
        PIPE.request(self.session, "p5g", method="target.run", number=self.number)


# ---------------------------------------------------------------- wake_for_reset

def _timer(runtime, capability, code, method, *arguments):
    timer = _set(code, "_timer")
    if timer is None:
        return UNSET
    if method == "due":
        return plain(timer.due)
    return plain(getattr(timer, method)(*arguments))


def _start(runtime, capability, code, number):
    start = _set(code, "_start")
    if start is None:
        return UNSET
    start(_Target(runtime._session, number))
    return None


# ---------------------------------------------------------------- crash_restart

def _stop(runtime, capability, code, method, *arguments):
    stop = _set(code, "_stop")
    if stop is None:
        return UNSET
    return plain(getattr(stop, method)(*arguments))


def _notify(runtime, capability, code):
    notify = _set(code, "_notify")
    if notify is None:
        return UNSET
    return plain(notify(runtime.paths))


# ---------------------------------------------------------------- idle_update_check

def _updatecheck():
    return sys.modules[UPDATECHECK]


def _answered(found):
    """(code, printed) as `offer(*answered)` and `said` read it: `printed` as `_last` takes it (`str(printed or "")`)."""
    if found is None:
        return None
    code, printed = found
    return [plain(code), printed if isinstance(printed, str) else str(printed or "")]


def _run(runtime, capability, code, script, home):
    module = _updatecheck()
    run = _set(code, "_run")
    current = module.run_check
    if run is not None and run is not current:
        return {"answered": _answered(run(Path(script), runtime.paths.home)), "said": []}
    if getattr(current, "__advproxy_reference__", None) is not None:
        return {"own": True}                    # the module's own run_check: car-adv's, over the test's hands
    why = []
    answered = current(Path(script), runtime.paths.home, said=why)
    return {"answered": _answered(answered), "said": [each if isinstance(each, str) else None for each in why]}


def _managed(runtime, capability, code):
    managed = _set(code, "_managed")
    if managed is None:
        return UNSET                            # the administrator's switch in this user's registry is never read
    return plain(managed())


def _installed(runtime, capability, code):
    return plain((_set(code, "_installed") or _updatecheck()._installed_version)())


def _log(runtime, capability, code, line):
    (_set(code, "_log") or _updatecheck()._log_line)(line)
    return None


def _exe(runtime, capability, code):
    from codex_auto_resume import pwsh
    from .worlds import _patched
    executable = _patched(pwsh, "executable")
    if executable is None:
        return None                             # an unpatched pwsh.executable is no PowerShell here
    found = executable()
    return None if found is None else str(found)


def _environ(runtime, capability, code):
    return [[name, value] for name, value in os.environ.items()]


def _popen(runtime, capability, code, argv, environment):
    import subprocess
    from .pipe import _POPEN
    popen = subprocess.Popen
    if popen is _POPEN:
        return {"not_started": True}            # no real process is started here: only a test's patched Popen
    try:
        process = popen(list(argv), stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                        env=dict((name, value) for name, value in environment),
                        creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    except OSError:
        return {"not_started": True}
    return {"process": _keep(runtime, "_p5g_processes", process)}


def _communicate(runtime, capability, code, number, seconds):
    import subprocess
    process = _kept(runtime, "_p5g_processes")[number]
    try:
        printed, _errors = process.communicate(timeout=seconds)
    except subprocess.TimeoutExpired:
        return {"late": True}
    return {"code": plain(process.returncode), "printed": printed.hex()}


def _leave(runtime, capability, code, number):
    import threading
    process = _kept(runtime, "_p5g_processes").pop(number)
    threading.Thread(target=process.communicate, daemon=True).start()
    return None


# ---------------------------------------------------------------- usage_analytics

def _homes(runtime, capability, code):
    homes = _set(code, "_homes")
    if homes is None:
        return UNSET                            # this PC's watched Codex homes are never named
    return [os.fspath(each) for each in list(homes())]


def _source(runtime, capability, code, home):
    source = _set(code, "_source")
    if source is None:
        return UNSET                            # car-adv's LocalSource of the home the test's homes named
    return {"object": _keep(runtime, "_p5g_sources", source(home))}


def _project(runtime, capability, code, number, thread):
    return plain(_kept(runtime, "_p5g_sources")[number].project_key(thread))


def _pass_bytes(runtime, capability, code):
    """codex.tokens' PASS_BYTES as the test has it now (a `mock.patch.object(tokens, "PASS_BYTES", ...)`)."""
    return sys.modules["codex_auto_resume_advanced.codex.tokens"].PASS_BYTES


def _clock(runtime, capability, code):
    clock = _set(code, "_clock")
    if clock is None:
        return UNSET
    return plain(clock())


def _local(runtime, capability, code, seconds):
    local = _set(code, "_local")
    if local is None:
        return UNSET                            # car-platform's local clock, the reference's time.localtime
    found = local(seconds)
    return [found.tm_year, found.tm_mon, found.tm_mday, found.tm_hour, found.tm_min, found.tm_sec, found.tm_wday]


# ---------------------------------------------------------------- win/waketimer over the test's kernel and power

def _waketimer():
    return sys.modules[WAKETIMER]


def _handle(found):
    return found if found is None or isinstance(found, (bool, int)) else bool(found)


def _kernel(runtime, capability, code, method, *arguments):
    import ctypes as C
    kernel = code._kernel_object
    if method == "create":
        return _handle(kernel.CreateWaitableTimerExW(None, None, 0, arguments[0]))
    if method == "set":
        handle, due, period, resume = arguments
        due = C.c_longlong(due)
        return bool(kernel.SetWaitableTimer(handle, C.byref(due), period, None, None, resume))
    if method == "cancel":
        return bool(kernel.CancelWaitableTimer(arguments[0]))
    if method == "close":
        return bool(kernel.CloseHandle(arguments[0]))
    if method == "status":
        status = _waketimer().SYSTEM_POWER_STATUS()
        if not kernel.GetSystemPowerStatus(C.byref(status)):
            return None
        return status.ACLineStatus
    if method == "free":
        kernel.LocalFree(_kept(code, "_p5g_schemes").pop(arguments[0]))
        return None
    raise AttributeError(method)


def _power(runtime, capability, code, method, *arguments):
    import ctypes as C
    from ctypes import wintypes as W
    import uuid
    module = _waketimer()
    power = code._power_object
    if method == "scheme":
        scheme = C.POINTER(module.GUID)()
        found = power.PowerGetActiveScheme(None, C.byref(scheme))
        number = _keep(code, "_p5g_schemes", scheme) if scheme else None
        return [found if isinstance(found, int) and not isinstance(found, bool) else None, number]
    if method == "read":
        dc, number, subgroup, setting = arguments
        value = W.DWORD(0)
        read = power.PowerReadDCValueIndex if dc else power.PowerReadACValueIndex
        found = read(None, _kept(code, "_p5g_schemes")[number], C.byref(module.GUID.of(uuid.UUID(hex=subgroup))),
                     C.byref(module.GUID.of(uuid.UUID(hex=setting))), C.byref(value))
        return [found if isinstance(found, int) and not isinstance(found, bool) else None, value.value]
    raise AttributeError(method)


# ---------------------------------------------------------------- win/stopflag over the test's kernel, the page's view

def _events(runtime, capability, code, method, *arguments):
    kernel = code._kernel_object
    if method == "create":
        manual, initial, name = arguments
        return _handle(kernel.CreateEventW(None, manual, initial, name))
    if method == "open":
        access, inherit, name = arguments
        return _handle(kernel.OpenEventW(access, inherit, name))
    if method == "wait":
        found = kernel.WaitForSingleObject(arguments[0], arguments[1])
        return found if isinstance(found, int) and not isinstance(found, bool) else None
    if method == "close":
        return bool(kernel.CloseHandle(arguments[0]))
    raise AttributeError(method)


def _process_there(runtime, capability, code, pid):
    """core's `codexstart._process_there(pid)` as the test has it (a look at a process, never a signal to one)."""
    from codex_auto_resume.control import codexstart
    return bool(codexstart._process_there(int(pid)))


SEAMS = {"p5g_timer": _timer, "p5g_start": _start, "p5g_stop": _stop, "p5g_notify": _notify, "p5g_run": _run,
         "p5g_managed": _managed, "p5g_installed": _installed, "p5g_log": _log, "p5g_exe": _exe,
         "p5g_environ": _environ, "p5g_popen": _popen, "p5g_communicate": _communicate, "p5g_leave": _leave,
         "p5g_homes": _homes, "p5g_source": _source, "p5g_project": _project, "p5g_clock": _clock, "p5g_pass_bytes": _pass_bytes,
         "p5g_local": _local, "p5g_kernel": _kernel, "p5g_power": _power, "p5g_events": _events,
         "p5g_process_there": _process_there}

# The runtime's code's own methods a test calls (worlds.py RustCode METHODS; advserve `code_call`).
METHODS = {"wake_for_reset": ("look",)}
