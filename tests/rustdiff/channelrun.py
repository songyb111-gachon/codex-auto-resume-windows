"""Seat GF1 (v0.6.27 beta): an engine scenario run in parts, so a world one side left can be taken up by the other.

`enginerun.run` builds a fresh world for each scenario. A downgrade is one world two versions take in turn: the beta's
car-engine writes a take-back (P23, `channel_not_taken`, stored as `not_delivered_on_open`), and then v0.6.26's own
Engine, Store and LocalSource - or the beta again, for the comparison - carry on over the very same state and Codex
home. `part` runs one part through `enginerun.run` itself and, for a part that resumes, takes the world up where the
last part left it: the same id counter, the same item counter, the same clock (codexsim's home is opened, not made).

Like enginerun, this file is run in two interpreters and imports nothing of the product or of this checkout's tests:
the reference's side loads it by path in the tag's own Python (`reference_main`), the Rust side in the test process.
"""
from __future__ import annotations

import importlib.util
import json
from pathlib import Path


def load(path, name):
    found = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(found)
    found.loader.exec_module(module)
    return module


def part(enginerun, spec, codexsim, root, side, resume=None, **side_options) -> dict:
    """One part on one side: {trace, ids, items, now} - the trace as `enginerun.run` writes it, and what the next part
    resumes from. `resume` is an earlier part's answer, or None for a fresh world."""
    made = {}
    plain_ids, plain_home = enginerun.Ids, codexsim.CodexHome

    class Ids(plain_ids):
        def __init__(self):
            super().__init__()
            self.count = resume["ids"] if resume else 0
            made["ids"] = self

    class Home(plain_home):
        def __init__(self, root_):
            if resume is None:
                super().__init__(root_)
            else:                       # the databases are the earlier part's: opened, never made again
                self.root = Path(root_)
                self._items = resume["items"]
                self.clock = lambda: codexsim.BASE
            made["home"] = self

    spec = dict(spec)
    if resume is not None:
        spec["clock"] = resume["now"]
    enginerun.Ids, codexsim.CodexHome = Ids, Home
    try:
        trace = enginerun.run(spec, codexsim, root, side, **side_options)
    finally:
        enginerun.Ids, codexsim.CodexHome = plain_ids, plain_home
    now = spec.get("clock", codexsim.BASE + 10.0)
    for step in spec["steps"]:
        if step["op"] == "advance":
            now += float(step["by"])
        elif step["op"] == "clock":
            now = float(step["at"])
    return {"trace": trace, "ids": made["ids"].count, "items": made["home"]._items, "now": now}


def reference_main(request_path, out_path, enginerun_path):
    """The reference's entry: each named part resumes the world the request names, in the tag's own Python."""
    request = json.loads(Path(request_path).read_text(encoding="utf-8"))
    codexsim = load(request["codexsim"], "codexsim")
    enginerun = load(enginerun_path, "enginerun")
    answers = {}
    for name, job in request["parts"].items():
        try:
            answers[name] = part(enginerun, job["spec"], codexsim, Path(job["root"]), enginerun.ReferenceSide,
                                 resume=job.get("resume"))
        except Exception as error:      # a part the reference cannot run at all is said, not hidden
            answers[name] = {"failed": "%s: %s" % (type(error).__name__, error)}
    Path(out_path).write_text(json.dumps(answers, ensure_ascii=False), encoding="utf-8")
