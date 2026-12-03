"""`Runtime.run_measurement` as car-adv's (seat proxy4b3, advserve `p4b3` call `runtime.run_measurement`,
examples/advserve/ops_proxy4b3.rs): car-adv's `Runtime::run_measurement` over the seams the runtime was given
(`measure_session_factory=`, `measure_backend=`, `measure_launcher=`, `measure_cli=`, `measure_ipc=`, `measure_hands=`,
`evidence_dir=`), each asked back here as proxy4b2's `measure.run` asks them, and over asked live builders: a test's
replacement of `measure.live_launcher` or `measure.live_hands` is called here; one it did not replace is refused (the
reference's own would open a real session, start MW's WMI chain or arm a real wake timer on this PC). A test's replaced
`measure.run` is called here with what car-adv's runtime handed it - the hands the live builder made, as they are.
"""
from __future__ import annotations

import sys

from . import proxy4b2_measure
from .pipe import PIPE, plain

LIVE = ("live_backend", "live_session_factory", "live_launcher", "live_cli", "live_ipc", "live_hands")


class _RunAsker(proxy4b2_measure._Asker):
    """The test's side of one `run_measurement`: proxy4b2's answers, and the live builders and a replaced run."""

    def __init__(self, runtime, **hands):
        super().__init__(**hands)
        self.runtime = runtime

    def _live(self, line):
        module = proxy4b2_measure._module()
        if line["kind"] == "launcher":
            self.launcher = module.live_launcher(self.runtime.paths)
            return None
        self.hands = module.live_hands(self.backend, self.runtime.paths)
        return [name for name, hand in dict(self.hands).items() if isinstance(name, str) and callable(hand)
                and name != "codex_restart"]

    def _replaced_run(self, line):
        from codex_auto_resume_advanced.vocabulary import Measurement
        measure = self.runtime._measure
        found = proxy4b2_measure._module().run(
            Measurement(line["measurement"]), session_factory=self.factory, launcher=self.launcher,
            backend=self.backend, thread=line["thread"] if line["thread_given"] else None,
            may_spend=bool(line["may_spend"]), directory=measure["evidence_dir"], clock=self.runtime.clock,
            cli=self.cli, ipc=self.ipc, hands=self.hands)
        return dict(found)


def _replaced(module) -> list:
    from . import worlds
    return [name for name in LIVE if worlds._patched(module, name) is not None]


def measuring_fields(runtime, asker_class=_RunAsker):
    """The fields of a request whose runtime's measurement seams car-adv asks back (advserve
    `ops_proxy4b3::measuring_of`): (the asker, which the caller keeps for the request, and the fields)."""
    module = proxy4b2_measure._module()
    from codex_auto_resume import config
    given = runtime._measure
    factory, hands = given["session_factory"], given["hands"]
    asker = asker_class(runtime, clock=runtime.clock, factory=factory, launcher=given["launcher"],
                        backend=given["backend"], cli=given["cli"], ipc=given["ipc"], hands=dict(hands or {}))
    number = PIPE.session(asker)
    getter = getattr(sys, "getwindowsversion", None)
    windows = None
    if getter is not None:
        running = getter()
        windows = "%d.%d.%d" % (running.major, running.minor, running.build)
    timing = {field: getattr(module, name) for field, name in proxy4b2_measure.TIMING.items() if hasattr(module, name)}
    return asker, dict(
        asker=number, session_factory=factory is not None,
        takes_home=factory is not None and proxy4b2_measure._takes(factory, "home"),
        takes_config=factory is not None and proxy4b2_measure._takes(factory, "config"),
        launcher=given["launcher"] is not None, ipc=given["ipc"] is not None, cli=given["cli"] is not None,
        hands=[name for name, hand in dict(hands or {}).items() if isinstance(name, str) and callable(hand)
               and name != "codex_restart"],
        hands_given=hands is not None, backend=proxy4b2_measure._backend(given["backend"]),
        evidence_dir=None if given["evidence_dir"] is None else str(given["evidence_dir"]),
        timing=timing, product_version=config.version(), windows_build=windows, live=_replaced(module),
        run_replaced=module.run is not proxy4b2_measure.measure_run)


def run_measurement(runtime, measurement, thread=None, may_spend=False):
    from codex_auto_resume_advanced.vocabulary import Measurement
    measurement = Measurement(measurement)
    asker, fields = measuring_fields(runtime)
    found = PIPE.request(
        runtime._session, "p4b3", method="runtime.run_measurement", measurement=str(measurement),
        thread=plain(thread), thread_given=thread is not None, may_spend=bool(may_spend), **fields)
    del asker
    return dict(found)
