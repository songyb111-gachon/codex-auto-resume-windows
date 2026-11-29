"""The forwarders of seat proxy5e for report.github: gh as the report runs it, car-adv's (advserve `p5e`,
examples/advserve/ops_proxy5e_github.rs), each with the reference's signature.

    find_gh, environment, blob_sha, inspect, publish, run_process    (car_adv::report::github)

What the reference reads of this process at the call is handed: PATH and `Path.cwd()` (find_gh), `os.environ`
(environment). A runner the test hands (ghfake's FakeGh) is asked for every gh - never a process, never the network:
its answer, or its raise by class (GhTimeout, OSError, ValueError, SubprocessError, any other). `before` (publish) is
asked before every write with what was written so far, which the test's `Ready.written` shows at that moment; a
ReportRefused it raises comes back with its code, any other raise as itself. The reference's own `run_process` -
GhSession's default runner - is car-adv's ProcessRunner over car-platform's job object (a process of the test's own
argument list, started suspended and windowless, in the job, as the product starts gh).

`Ready`, `Sent`, `Web`, `ReportRefused` and `GhTimeout` are the reference's classes, built from car-adv's answers.
"""
from __future__ import annotations

import os
from pathlib import Path
import subprocess
import sys

from .pipe import PIPE, plain
from .proxy5e_report import _Asker


def _github():
    return sys.modules["codex_auto_resume_advanced.report.github"]


def _reference(name):
    found = getattr(_github(), name)
    return getattr(found, "__advproxy_reference__", None) or found


class _GhAsker(_Asker):
    """car-adv's raises made the reference's classes of report.github; a raise the test's `before` made, kept whole."""

    def __init__(self, **answers):
        super().__init__(**answers)
        self.kept = None

    def raised(self, reply):
        name, word = reply.get("raised"), reply.get("word")
        github = _github()
        if name == "ReportRefused":
            return github.ReportRefused(word)
        if name == "GhTimeout":
            return github.GhTimeout()
        if self.kept is not None and type(self.kept).__name__ == name:
            return self.kept
        return super().raised(reply)


def _call(method, *arguments, **answers):
    asker = _GhAsker(**answers)
    number = PIPE.session(asker)
    try:
        return PIPE.request(number, "p5e", method=method, asker=number, args=[plain(each) for each in arguments])
    finally:
        del asker


def _ours(runner) -> bool:
    """The reference's own `run_process` (GhSession's default) or its forwarder: the product's runner."""
    return runner is _reference("run_process") or runner is run_process


def _runner_seam(runner):
    """The test's runner, asked for one gh: (code, out, err), or its raise by class."""
    def seam(line):
        call = line["call"]
        stdin = bytes(call["stdin"]) if call["stdin"] is not None else None
        try:
            code, out, err = runner(list(call["argv"]), env=dict(call["env"]), cwd=call["cwd"], stdin=stdin,
                                    timeout=call["timeout"], creationflags=call["flags"])
        except _github().GhTimeout:
            return {"timeout": True}
        except (OSError, ValueError, subprocess.SubprocessError) as error:
            return {"failed": type(error).__name__}
        return {"answer": [code, out, err]}
    return seam


def _ready_value(ready) -> dict:
    return {name: getattr(ready, name) for name in ("exe", "who", "login", "fork", "branch", "target", "base",
                                                    "has_fork", "has_branch", "cwd", "written")}


def _inspected(found):
    github = _github()
    from codex_auto_resume_advanced.vocabulary import WebReason
    kind = found["kind"]
    if kind == "web":
        return github.Web(WebReason(found["why"]), who=found["who"])
    if kind == "sent":
        return github.Sent(found["url"])
    fields = dict(found["ready"])
    written = fields.pop("written")
    made = github.Ready(**fields)
    made.written.extend(written)
    return made


# ------------------------------------------------------------------ finding gh, its environment, its blob

def find_gh(path=None, *, unsafe=()):
    return _call("github.find_gh", os.environ.get("PATH", "") if path is None else path,
                 [str(place) for place in unsafe], str(Path.cwd()))


def environment() -> dict:
    return dict(_call("github.environment", [[name, value] for name, value in os.environ.items()]))


def blob_sha(raw: bytes) -> str:
    return _call("github.blob_sha", list(raw))


# ------------------------------------------------------------------ the process

def run_process(argv, *, env, cwd, stdin, timeout, creationflags=None):
    code, out, err = _call("github.run_process", [str(each) for each in argv],
                           [[name, value] for name, value in dict(env).items()], str(cwd),
                           None if stdin is None else list(stdin), timeout)
    return code, out, err


# ------------------------------------------------------------------ a check and the writes

def inspect(raw, report, login, *, exe, cwd, runner=None, sleep=None):
    answers = {} if runner is None or _ours(runner) else {"runner": _runner_seam(runner)}
    found = _call("github.inspect", list(raw), report, login, exe, str(cwd), bool(answers), **answers)
    return _inspected(found)


def publish(ready, raw, report, *, before, runner=None, sleep=None):
    import time
    sleep = time.sleep if sleep is None else sleep
    holder = {}

    def asked_before(line):
        ready.written[:] = line["written"]
        try:
            before()
        except _github().ReportRefused as refusal:
            return {"refused": str(refusal.code)}
        except BaseException as error:     # noqa: BLE001 - the stop's own raise, given back whole
            holder["asker"].kept = error
            return {"raised": type(error).__name__}
        return {}

    def asked_sleep(line):
        sleep(line["seconds"])
        return {}

    def asked_written(line):
        ready.written[:] = line["written"]
        return {}

    answers = dict(before=asked_before, sleep=asked_sleep, written=asked_written)
    if runner is not None and not _ours(runner):
        answers["runner"] = _runner_seam(runner)
    asker = _GhAsker(**answers)
    holder["asker"] = asker
    number = PIPE.session(asker)
    try:
        return PIPE.request(number, "p5e", method="github.publish", asker=number,
                            args=[plain(_ready_value(ready)), list(raw), plain(report), "runner" in answers])
    finally:
        del asker
