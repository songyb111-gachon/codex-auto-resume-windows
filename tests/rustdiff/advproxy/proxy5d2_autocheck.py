"""`autocheck.probe_engine` as car-adv's (seat proxy5d2, advserve `p5d2` call `autocheck.probe`,
examples/advserve/ops_proxy5d2.rs): MAUTO's probe of the check's own commands, car-adv's `autocheck::probe_engine` on
its own scratch home (made and removed by car-adv), with the engine asked here as the test stands in for it
(car-adv's test seam `autocheck::stand_in`):

* the signature's answer - the test's replaced `pairing.official_engine` (else car-adv's own over a machine with
  nothing on it: no package root, no signer);
* core's engine check - the test's replaced `transport.Backend._compatible`, called on the reference's Backend for
  car-adv's scratch home; an unreplaced one is refused (it would run the real codex.exe): the engine is not accepted;
* each child - the test's replaced `subprocess.run`, called with the keywords the reference's `_child` and
  `_bare_schema` call it with; an unreplaced one is refused as a child that could not start. Nothing is started here.

run_once and tend stay the reference's (the watcher's own run; their worlds wait).
"""
from __future__ import annotations

import inspect
from pathlib import Path
import sys

from .pipe import PIPE, plain

_MODULE = "codex_auto_resume_advanced.autocheck"


def _autocheck():
    return sys.modules[_MODULE]


def _own(found, module, qualname) -> bool:
    """Whether `found` is the reference's own function `qualname` of `module` (not a test's replacement)."""
    return inspect.isfunction(found) and found.__module__ == module and found.__qualname__ == qualname


class _ProbeAsker:
    """The test's side of one probe: its stand-ins for the engine, asked by car-adv."""

    def answer(self, line):
        try:
            value = getattr(self, "_" + line["name"])(line)
        except BaseException as error:     # noqa: BLE001 - the test's raise, said to car-adv by class
            return {"raised": type(error).__name__}
        return {"value": plain(value)}

    def _official(self, line):
        from codex_auto_resume.codex import pairing
        found = pairing.official_engine
        if _own(found, pairing.__name__, "official_engine"):
            return None
        return found(Path(line["exe"]))[0] is True

    def _compatible(self, line):
        from codex_auto_resume.codex import transport
        if _own(transport.Backend.__dict__.get("_compatible"), transport.__name__, "Backend._compatible"):
            raise RuntimeError("the advanced proxy runs no codex.exe")
        backend = transport.Backend(Path(line["home"]), Path(line["exe"]))
        backend._compatible()
        return backend.engine_version

    def _child(self, line):
        import subprocess
        run = subprocess.run
        if _own(run, subprocess.__name__, "run"):
            return None
        module = _autocheck()
        argv, cwd, keep = list(line["argv"]), line["cwd"], bool(line["keep"])
        env = {str(name): str(value) for name, value in line["env"]}
        try:
            if keep:
                done = run(argv, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
                           encoding="utf-8", errors="replace", timeout=module.CHILD_SECONDS,
                           creationflags=module.NO_WINDOW, shell=False, cwd=cwd, env=env)
            else:
                done = run(argv, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                           timeout=module.CHILD_SECONDS, creationflags=module.NO_WINDOW, shell=False, cwd=cwd, env=env)
        except (OSError, subprocess.SubprocessError, ValueError):
            return None
        passed = done.returncode == 0
        if not keep:
            return [bool(passed), ""]
        printed = done.stdout if passed else ""
        if not isinstance(printed, str):
            return None
        return [bool(passed), printed]


def probe_engine(exe) -> dict:
    asker = _ProbeAsker()
    number = PIPE.session(asker)
    from codex_auto_resume import config
    found = PIPE.request(number, "p5d2", method="autocheck.probe", asker=number, exe=str(exe),
                         product_version=config.version())
    del asker
    return dict(found)
