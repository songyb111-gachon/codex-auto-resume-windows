"""The forwarder of seat proxy5e2 for report.flow: the compatibility report's jobs, car-adv's `report::flow::Flow`
(advserve `p5e`, examples/advserve/ops_proxy5e_flow.rs), with the reference's signature.

    report.flow   Flow (its jobs car-adv's; `job` car-adv's, `wait` read here as the reference's)

A test's `make` (`flow.Flow(paths, runner=..., find_gh=..., ...)`) builds car-adv's flow in advserve: every hand it was
given - and every default the reference reads at the time (`time.time()`, `config.version()`, the document module's
`windows_version`, `inuse.home(paths)` inside the run's temp tree, the records module's `watcher_view`, the github
module's `find_gh`) - is asked on the flow's own second pipe (proxy5e_side.py), answered on a thread of this process,
so a job's gh that holds and the test's next bridge command cross as the reference's threads do. The runtime's make
hands car-adv's runtime this flow (runtime.py `_make` answers `{"flow": ...}`), which surfaces' report commands reach.

gh never runs here: a runner the test handed is asked; the reference's own `run_process` (which starts gh) answers as a
gh that cannot be started. A test's replacement of `github.publish` raising (`side_effect=KeyError(...)`) raises where
car-adv's flow calls publish (car-adv `Config.patched`, a test seam). The shipped make (`report.make`, compat_report's
own: scripts/build/advanced_shots.py's seed) is ASKED in advserve: its hands are this module's defaults, asked of the runtime as
the world `p5e_flow` (registered in worlds.SEAMS).
"""
from __future__ import annotations

import os
from pathlib import Path
import time

from .pipe import PIPE, plain
from .proxy5e_report import _Asker
from .proxy5e_side import Side

_DEFAULT = object()


def _module(name):
    """The reference module as the test has it - imported here where nothing has yet (the shipped make's world is asked
    before anything imported report.records: the reference's `report.make` imports the flow, and so it, first)."""
    import importlib
    return importlib.import_module("codex_auto_resume_advanced." + name)


def _patched_raise(name):
    """The class `github.<name>` raises where a test replaced it with a mock raising (its side_effect), else None."""
    found = getattr(_module("report.github"), name, None)
    if found is None or not hasattr(found, "side_effect") or not hasattr(found, "assert_called"):
        return None
    effect = found.side_effect
    if isinstance(effect, BaseException):
        return type(effect).__name__
    if isinstance(effect, type) and issubclass(effect, BaseException):
        return effect.__name__
    return None


class _Hands:
    """What car-adv's flow asks of the test: the hands given, else the reference's defaults as the test has them."""

    def __init__(self, paths, *, runner=None, find_gh=None, sleep=None, clock=None, view=None):
        self.paths = paths
        self.runner = runner
        self.find_gh = find_gh
        self.sleep = sleep
        self.clock = clock if clock is not None else (lambda: time.time())
        self.view = view

    def answer(self, name, line):
        if name == "runner":
            from .proxy5e_github import _runner_seam
            return _runner_seam(self.runner)(line)
        if name == "find_gh":
            if self.find_gh is not None:
                found = self.find_gh()
            else:
                import codex_auto_resume
                found = _module("report.github").find_gh(
                    unsafe=(self.paths.home, Path(codex_auto_resume.__file__).resolve().parents[1]))
            return None if found is None else str(found)
        if name == "sleep":
            (self.sleep or time.sleep)(line["seconds"])
            return None
        if name == "clock":
            return self.clock()
        if name == "home":
            # ReportMutex's name: `Path.home()` as the test has it (core's win.sync.Mutex)
            return os.path.normcase(str(Path.home().resolve()))
        if name == "version":
            from codex_auto_resume import config
            return config.version()
        if name == "windows":
            return _module("report.document").windows_version()
        if name == "codex_home":
            from codex_auto_resume_advanced.codex import inuse
            from .worlds import _inside_run
            found = _inside_run(inuse.home(self.paths), "Codex home")
            return {"home": None if found is None else str(found)}
        if name == "view":
            return {"view": self.view() if self.view is not None else _module("report.records").watcher_view(self.paths)}
        if name == "patched":
            return _patched_raise(line["function"])
        raise LookupError(name)


_NAMES = ("runner", "find_gh", "sleep", "clock", "home", "version", "windows", "codex_home", "view", "patched")


class Flow:
    """`flow.Flow(paths, *, runner=, find_gh=, mutex=, sleep=, clock=, product_version=, windows=, codex_home=,
    view=)`: car-adv's flow in advserve, for the life of this object."""

    def __init__(self, paths, *, runner=_DEFAULT, find_gh=None, mutex=_DEFAULT, sleep=_DEFAULT, clock=None,
                 product_version=None, windows=None, codex_home=None, view=None):
        github = _module("report.github")
        reference = getattr(github.run_process, "__advproxy_reference__", None)
        runner = github.run_process if runner is _DEFAULT else runner
        if mutex is not _DEFAULT and mutex is not getattr(_module("report.flow"), "ReportMutex", None):
            raise NotImplementedError("advproxy: a report mutex of the test's own is not forwarded (proxy5e_flow.py)")
        self.paths = paths
        self.runner = runner
        self.sleep = time.sleep if sleep is _DEFAULT else sleep
        self.clock = clock if clock is not None else (lambda: time.time())
        self.product_version = product_version
        self.windows = windows
        ours = runner is github.run_process or (reference is not None and runner is reference)
        self._hands = _Hands(paths, runner=None if ours else runner, find_gh=find_gh,
                             sleep=None if sleep is _DEFAULT else sleep, clock=clock, view=view)
        hands = self._hands
        self._side = Side({name: (lambda line, name=name: hands.answer(name, line)) for name in _NAMES})
        self._asker = _Asker()
        self._session = PIPE.session(self)
        given = {"runner": not ours, "sleep": sleep is not _DEFAULT, "product_version": product_version,
                 "windows": windows, "codex_home": None if codex_home is None else str(codex_home)}
        PIPE.request(self._session, "p5e", method="flow.new", asker=self._session, side=self._side.name,
                     args=[str(paths.home), plain(given)])
        # runtime.py `_make`: the code this make hands car-adv's runtime is this flow
        self._p5e_flow = self._session

    def answer(self, line):
        raise LookupError(line.get("ask"))

    def raised(self, reply):
        return self._asker.raised(reply)

    def job(self, job) -> dict:
        return PIPE.request(self._session, "p5e", method="flow.job", asker=self._session, args=[plain(job)])

    def wait(self, job, seconds=30.0) -> dict:
        """The job's status once it is no longer running, or as it stands after `seconds`: for tests."""
        from codex_auto_resume_advanced.vocabulary import ReportStatus
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            found = self.job(job)
            if found["status"] != ReportStatus.RUNNING:
                return found
            time.sleep(0.01)
        return self.job(job)


# ------------------------------------------------------------------ the shipped make's asked world

def _flow_seam(runtime, capability, code, name, fields=None):
    """car-adv's shipped report flow asks one of its hands (advserve `ops_proxy5e_flow::shipped`): the reference's
    defaults for `Flow(runtime.paths)`, as the test has them."""
    hands = runtime.__dict__.get("_p5e_flow_hands")
    if hands is None:
        hands = runtime.__dict__["_p5e_flow_hands"] = _Hands(runtime.paths)
    return hands.answer(name, dict(fields or {}))


def _register():
    from . import worlds
    worlds.SEAMS.setdefault("p5e_flow", _flow_seam)


_register()
