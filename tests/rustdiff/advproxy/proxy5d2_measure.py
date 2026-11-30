"""The bridge's two measurement commands as car-adv's (seat proxy5d2, advserve `p5d2` call `surface`,
examples/advserve/ops_proxy5d2.rs): `surfaces.answer(runtime, "bridge", {"command": "measure" | "measure-verdict"})`
and `surfaces.bridge(runtime, command, argument)` for a runtime of car-adv's are car-adv's `surfaces::bridge`, with the
surfaces' world's `measuring` handing it the seams this runtime was given (`measure_session_factory=`,
`measure_backend=`, ..., `evidence_dir=`), each asked back here as proxy4b3's `run_measurement` asks them
(`proxy4b3_measure.measuring_fields`). Every other command and surface is s73a's.

The live builders are proxy4b3's (refused: the reference's own would open a real session or discover this PC's
Codex), but for two a test stands in for itself, which are built here over its own stand-ins and then read and asked
as a given one is:

* the live backend (`measure.live_backend(paths)`), where the test replaced `measure.live_backend`, or
  `inuse.backend`, or both core's `config.discover_codex_exe` and `transport.Backend` - never this PC's discovery or a
  real Codex's check;
* the live session factory (`measure.live_session_factory(paths, backend)`), where the test replaced
  `measure.live_session_factory` or `measure.Session` - the sessions it opens are the test's.
"""
from __future__ import annotations

import inspect

from . import proxy4b2_measure, proxy4b3_measure, s73a
from .pipe import PIPE, plain

COMMANDS = ("measure", "measure-verdict")


def _replaced(module, name, home=None):
    """`module.name` where a test replaced it (a function or class not the reference's own), else None."""
    found = getattr(module, name, None)
    if found is None:
        return None
    if (inspect.isfunction(found) or inspect.isclass(found)) and found.__module__ == (home or module.__name__) \
            and found.__name__ == name:
        return None
    return found


def _stood_in():
    """(the live backend, the live session factory) a test stood in for itself."""
    from codex_auto_resume import config
    from codex_auto_resume.codex import transport
    from codex_auto_resume_advanced.codex import inuse
    module = proxy4b2_measure._module()
    replaced = set(proxy4b3_measure._replaced(module))
    backend = ("live_backend" in replaced or _replaced(inuse, "backend") is not None
               or (_replaced(config, "discover_codex_exe") is not None
                   and _replaced(transport, "Backend") is not None))
    session = ("live_session_factory" in replaced
               or _replaced(module, "Session", "codex_auto_resume_advanced.codex.protocol") is not None)
    return backend, session


class _BridgeAsker(proxy4b3_measure._RunAsker):
    """proxy4b3's asker, and the two live builders a test stood in for, built over its stand-ins."""

    def _live(self, line):
        module = proxy4b2_measure._module()
        if line["kind"] == "backend":
            self.backend = module.live_backend(self.runtime.paths)
            return proxy4b2_measure._backend(self.backend)
        if line["kind"] == "session_factory":
            self.factory = module.live_session_factory(self.runtime.paths, self.backend)
            return None
        return super()._live(line)


def _measuring(runtime, part, *arguments):
    asker, fields = proxy4b3_measure.measuring_fields(runtime, _BridgeAsker)
    backend, session = _stood_in()
    reply = PIPE.request(runtime._session, "p5d2", method="surface", args=[part, *[plain(each) for each in arguments]],
                         live_backend_asked=backend, live_session_asked=session, **fields)
    del asker
    if "defer" in reply:
        from codex_auto_resume.domain.plug import DEFER
        return DEFER
    return reply.get("value")


def answer(runtime, name, facts):
    if s73a._rust(runtime) and str(name) == "bridge" and isinstance(facts, dict) \
            and facts.get("command") in COMMANDS:
        return _measuring(runtime, "answer", name, facts)
    return s73a.answer(runtime, name, facts)


def bridge(runtime, command, argument):
    if s73a._rust(runtime) and command in COMMANDS:
        return _measuring(runtime, "bridge", command, argument)
    return s73a.bridge(runtime, command, argument)
