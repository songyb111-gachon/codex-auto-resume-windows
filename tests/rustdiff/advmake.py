"""A capability whose `make` raises (Integration 14, item k; AUDIT S7.2a3): what the watcher's log says and where the
capability stands after, on the reference tag's own trees and through the advanced proxy (advserve), line by line.

The reference's `Runtime._code_of` lets the class `definition.make(paths)` raised out to the hook point that asked
(`ask`, `tick`, ...), whose `except` trips the capability and says it in the watcher's log (`_said_raised`: "advanced
<id>: a hook raised <class> (from <cause>)"). car-adv's runtime learns the class through `runtime::make_raised` (S7.3d2);
advserve's makers hand it what the test's `make` raised, so the line names that class, never car-adv's TypeError of a
code that is no code. (A `make` that answers None is not here: the reference keeps None as the code and its hook raises
AttributeError, where car-adv says TypeError and asks the `make` again - a difference only a test's `make` reaches,
named in GROUNDWORK "Integration 14" for a product seat.)

The scenario is advsurface.py's shape: one script, run as the tag ships and with tests/rustdiff/shim.py installed under
CODEX_AR_CORE=rust; every home is the run's scratch folder.
"""
from __future__ import annotations

from pathlib import Path

from rustdiff import advref
from rustdiff.advsurface import PRELUDE_RUST, SHIM, advserve

SCRIPT = r'''
import json, logging, os, shutil, sys
from pathlib import Path

from codex_auto_resume import config, l10n
from codex_auto_resume.logbook import LOGGER_NAME
from codex_auto_resume.domain.plug import DEFER, Point
from codex_auto_resume_advanced import policy, statement
from codex_auto_resume_advanced.registry import CapabilityDef, Ceilings, Registry
from codex_auto_resume_advanced.runtime import Runtime

NOW = 1_800_000_000.0
ENGINE = "0.155.0"
COMPAT = "not_loaded_recovery"
lines = []


class Catch(logging.Handler):
    def emit(self, record):
        lines.append(record.getMessage())


logger = logging.getLogger(LOGGER_NAME)
logger.addHandler(Catch())
logger.setLevel(logging.INFO)


class Boom(OSError):
    pass


def chained():
    try:
        raise OSError("C:\\Users\\ExampleUser\\secret")
    except OSError as exc:
        raise RuntimeError("the make's own words") from exc


def raising(kind):
    def make(paths):
        if kind == "chained":
            chained()
        raise {"RuntimeError": RuntimeError, "OSError": OSError, "KeyError": KeyError, "ValueError": ValueError,
               "TypeError": TypeError, "Boom": Boom, "MemoryError": MemoryError,
               "PermissionError": PermissionError}[kind]("words never said")
    return make


profile = Path(os.environ["CODEX_HOME"])
directory = profile / "locales"
shutil.copytree(statement.DIRECTORY, directory)
for locale in l10n.LOCALES:
    path = directory / ("%s.json" % locale)
    table = json.loads(path.read_text(encoding="utf-8"))
    for field in statement.FIELDS:
        table[statement.key("test_wake", field)] = "test_wake %s (%s)" % (field, locale)
    path.write_text(json.dumps(table, ensure_ascii=False, indent=2), encoding="utf-8")
catalogs = statement.Catalogs(directory)
view = {"status": "ok", "engine": {"found": True, "version": ENGINE},
        "capabilities": {COMPAT: {"state": "COMPATIBLE", "reason": "local_checks_passed"}}}

for kind in ("RuntimeError", "OSError", "KeyError", "ValueError", "TypeError", "Boom", "MemoryError",
             "PermissionError", "chained"):
    definition = CapabilityDef(id="test_wake", points=frozenset({Point.TICK, Point.GATES}), revision=1,
                               departs_from=("A11",), compat=COMPAT, ceilings=Ceilings(per_day=3, per_conversation=2),
                               journal_prefix="tw", make=raising(kind), codes=("woke", "slept"))
    paths = config.Paths(profile / kind)
    paths.ensure()
    runtime = Runtime(paths, registry=Registry((definition,)), clock=lambda: NOW, policy=lambda: policy.NONE,
                      view=lambda: view, measured=lambda: {}, catalogs=catalogs)
    try:
        armed = runtime.arming.arm("test_wake", state="armed", revision=1,
                                   generation=runtime.state.meta()["generation"], acknowledged_version=ENGINE,
                                   actor="dashboard")
        print(kind, "armed", json.dumps(armed if isinstance(armed, (dict, list, str, int, type(None))) else str(armed)),
              flush=True)
    except Exception as error:
        print(kind, "arm RAISED", type(error).__name__, flush=True)
    del lines[:]
    try:
        answer = runtime.tick(None)
        print(kind, "tick", "DEFER" if answer is DEFER else type(answer).__name__, flush=True)
    except Exception as error:
        print(kind, "tick RAISED", type(error).__name__, flush=True)
    print(kind, "said", json.dumps(lines), flush=True)
    row = runtime.state.arming().get("test_wake") or {}
    print(kind, "row", json.dumps([str(row.get("state")), row.get("reason")]), flush=True)
    try:
        runtime.state.close()
    except Exception:
        pass
'''


def run(rust: bool) -> tuple:
    """(the lines printed, stderr's tail, the exit code) of one lane, in a TEMP of the run's own."""
    arguments = (str(SHIM), str(advserve())) if rust else ()
    done = advref.run((PRELUDE_RUST if rust else "") + SCRIPT, *arguments, timeout=900, private_temp=True)
    return (done.stdout.decode("utf-8", "replace").splitlines(), done.stderr.decode("utf-8", "replace")[-4000:],
            done.returncode)
