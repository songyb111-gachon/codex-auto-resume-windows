"""The forwarders of seat proxy5d for `codex.wmi_escape`: measurement MW's roles and probe, car-adv's
(`codex::wmi_escape`) through advserve's `p5d` call (examples/advserve/ops_proxy5d/wmi.rs), with the reference's
signatures - its private names too, as a test calls them by name.

    _heartbeat_main   car-adv's heartbeat over the test's hands: `kernel.process_context()` as patched, `os.getpid()`
    _helper_main      car-adv's helper on the reference's route: `pwsh.run` as the test patched it - unpatched it refuses
                      (PowerShellError), as no PowerShell would; nothing here asks WMI
    _role             car-adv's dispatch: the module's `_helper_main` / `_heartbeat_main` as the test has them, called here
    probe             car-adv's chain over the test's patched `startup.python_launcher`; no job, helper or heartbeat is
                      ever made through the proxy (the probe ends as where CreateJobObject failed)

The module's waits (`_HEARTBEAT_SECONDS`, `_HELPER_SECONDS`, `_WMI_TIMEOUT`, `_SETTLE_SECONDS`) go with each call as the
test has them patched.
"""
from __future__ import annotations

import builtins
import os
import sys

from .pipe import PIPE, plain

_MODULE = "codex_auto_resume_advanced.codex.wmi_escape"


def _wmi():
    return sys.modules[_MODULE]


def _waits() -> dict:
    module = _wmi()
    return {"heartbeat": module._HEARTBEAT_SECONDS, "helper": module._HELPER_SECONDS, "wmi": module._WMI_TIMEOUT,
            "settle": module._SETTLE_SECONDS}


class _Hands:
    """The test's side of one call: its patched `pwsh.run`, `kernel.process_context`, `startup.python_launcher`."""

    def raised(self, reply):
        return RuntimeError("%s: %s" % (reply.get("raised"), reply.get("message") or ""))

    def answer(self, line):
        from . import worlds
        name = line["name"]
        if name == "pwsh_run":
            from codex_auto_resume import pwsh
            run = worlds._patched(pwsh, "run")
            try:
                if run is None:
                    raise pwsh.PowerShellError("advproxy runs no PowerShell")
                run(line["script"], dict((key, value) for key, value in line["values"]), timeout=line["timeout"])
            except Exception as error:     # noqa: BLE001 - the helper's `except Exception: return`
                return {"ok": {"raised": type(error).__name__}}
            return {"ok": {"raised": None}}
        if name == "process_context":
            from codex_auto_resume.win import kernel
            context = kernel.process_context()
            return {"ok": {"in_job": plain(context.get("in_job")), "kill_on_close": plain(context.get("kill_on_close"))}}
        if name == "pid":
            return {"ok": os.getpid()}
        if name == "launcher":
            from codex_auto_resume import startup
            launcher = worlds._patched(startup, "python_launcher")
            if launcher is None:
                return {"ok": None}                # unpatched: no windowless interpreter here, nothing started
            try:
                return {"ok": str(launcher())}
            except Exception:                      # noqa: BLE001 - the probe's `except Exception: return facts`
                return {"ok": None}
        if name == "workdir":
            import tempfile
            return {"ok": tempfile.mkdtemp(prefix=line["prefix"])}
        if name == "remove":
            import shutil
            shutil.rmtree(line["folder"], ignore_errors=True)
            return {"ok": None}
        raise RuntimeError("advproxy: no such hand %r" % name)


def _call(method, *arguments):
    hands = _Hands()
    number = PIPE.session(hands)
    found = PIPE.request(number, "p5d", method="wmi." + method, args=[plain(each) for each in arguments],
                         waits=_waits(), asker=number)
    if "raised" in found:
        made = getattr(builtins, found["raised"], None)
        raise (made if isinstance(made, type) and issubclass(made, BaseException) else RuntimeError)(found["raised"])
    return found["ok"]


def _heartbeat_main(out_path) -> None:
    _call("heartbeat_main", str(out_path))


def _helper_main(src_paths, workdir, pythonw, bootstrap) -> None:
    _call("helper_main", src_paths, workdir, pythonw, bootstrap)


def _role(role, src_paths, rest) -> None:
    hand = _call("role", role, len(rest))
    module = _wmi()
    if hand == "helper":
        module._helper_main(src_paths, rest[0], rest[1], rest[2])
    elif hand == "heartbeat":
        module._heartbeat_main(rest[0])


def probe(paths=None) -> dict:
    return dict(_call("probe", _wmi()._src_paths() if os.name == "nt" else ""))
