"""Seat covadv's family (diffs_covadv.py): car-adv capability code the coverage seat found no test or diff reaching
(outputs/plans/v0627-rust/COVERAGE-unreached.md, T5), held to v0.6.26 the way advsurface.py holds the surfaces.

One scenario script per group, each run twice on the reference tag's own trees and on the reference's Python
(advref.run): once as the tag ships (every answer the tag's), once with tests/rustdiff/shim.py installed under
CODEX_AR_CORE=rust, so the runtime, its state and arming and every name advproxy/table.py forwards are car-adv's
(advserve). A function no table row forwards is asked of advserve's `covadv` calls (examples/advserve/ops_covadv.rs) on the
same scratch home, where the reference calls the tag's own function. What a script prints - one JSON line per answer,
journal and file read back - is compared line by line.

Every home is the run's scratch profile (advref.run's private temp); CODEX_HOME is that profile too, so no Codex of this
PC is read. Every hand that would reach Codex, a sign-in, a restart, a thread or the network is the script's own
stand-in, the same object on both lanes.

Not a test module (no `test` in its name, and not `diffs_*`).
"""
from __future__ import annotations

import os
from pathlib import Path

from rustdiff import advref

ROOT = Path(__file__).resolve().parents[2]
SHIM = ROOT / "tests" / "rustdiff" / "shim.py"
TESTS = ROOT / "tests"

PRELUDE_RUST = r'''
import importlib.util, os, sys
os.environ["CODEX_AR_CORE"] = "rust"
os.environ["CODEX_AR_ADVSERVE_EXE"] = sys.argv[2]
spec = importlib.util.spec_from_file_location("rustdiff_shim", sys.argv[1])
shim = importlib.util.module_from_spec(spec)
sys.modules["rustdiff_shim"] = shim
spec.loader.exec_module(shim)
assert shim.install()
assert "rustdiff_shim" in sys.modules
RUST = True
'''

PRELUDE_PYTHON = r'''
RUST = False
'''

# What every group's script starts with: printing, a runtime of the group's definitions, arming, the journal.
COMMON = r'''
import enum, json, os, sys, time
from pathlib import Path
sys.path.append(sys.argv[3])          # this checkout's tests/: codexsim, the scenario helpers (the same on both lanes)

from codex_auto_resume import config
from codex_auto_resume.domain.plug import DEFER
from codex_auto_resume_advanced import policy, registry, statement
from codex_auto_resume_advanced.registry import Registry
from codex_auto_resume_advanced.runtime import Runtime
from codex_auto_resume_advanced.vocabulary import Measurement, Verdict

ENGINE = "0.155.0"
NOW = 1_800_000_000.0
SHIPPED = {each.id: each for each in registry.REGISTRY}
profile = Path(os.environ["CODEX_HOME"])


def plain(value):
    if value is DEFER:
        return "DEFER"
    if isinstance(value, enum.Enum):
        return plain(value.value)
    if isinstance(value, dict):
        return {plain(key) if not isinstance(key, str) else key: plain(item) for key, item in value.items()}
    if isinstance(value, (list, tuple)):
        return [plain(item) for item in value]
    if isinstance(value, (set, frozenset)):
        return sorted(plain(item) for item in value)
    if isinstance(value, Path):
        try:
            return "<profile>/" + value.relative_to(profile).as_posix()
        except ValueError:
            return str(value)
    return value


def say(label, value):
    try:
        text = json.dumps(plain(value), ensure_ascii=False, sort_keys=False)
    except (TypeError, ValueError) as error:
        text = "UNPRINTABLE " + type(error).__name__
    print(label + " " + text, flush=True)


def call(label, function, *arguments, **options):
    try:
        found = function(*arguments, **options)
    except Exception as error:
        print(label + " RAISED " + type(error).__name__, flush=True)
        return None
    say(label, found)
    return found


class World:
    """The runtime's hands: the measurements, the clock and the compatibility view, changed by the scenario."""

    def __init__(self, *definitions):
        self.definitions = definitions
        self.measured = {}
        self.now = NOW

    def view(self):
        return {"status": "ok", "engine": {"found": True, "version": ENGINE},
                "capabilities": {each.compat: {"state": "COMPATIBLE", "reason": "local_checks_passed"}
                                 for each in self.definitions if each.compat}}


def make(home, *names):
    paths = config.Paths(home)
    paths.ensure()
    world = World(*(SHIPPED[name] for name in names))
    runtime = Runtime(paths, registry=Registry(world.definitions), clock=lambda: world.now, policy=lambda: policy.NONE,
                      view=world.view, measured=lambda: world.measured, catalogs=statement.CATALOGS)
    return paths, runtime, world


def arm(label, runtime, capability, state="armed"):
    definition = runtime.registry.get(capability)
    try:
        found = runtime.arming.arm(capability, state=state, revision=definition.revision,
                                   generation=runtime.state.meta()["generation"], acknowledged_version=ENGINE,
                                   warnings=[str(each) for each in runtime.arming.warnings(definition)],
                                   also=[each for each in definition.requires
                                         if runtime.states(fresh=True).get(each) != "armed"],
                                   actor="dashboard")
    except Exception as error:
        print(label + " RAISED " + type(error).__name__, flush=True)
        return
    say(label, found)
    runtime.states(fresh=True)


def journal(label, runtime):
    with runtime.state._read() as connection:
        if connection is None:              # no state written yet
            say(label, None)
            return
        say(label, [row[0] for row in connection.execute("SELECT code FROM journal ORDER BY rowid")])
'''

GROUPS: dict = {}

# ---------------------------------------------------------------- 1. the account card and the restart's busy rule
GROUPS["account"] = r'''
from codex_auto_resume_advanced.codex import account, restart as restarts
from codex_auto_resume_advanced.control import account as card

ONE = {"account": {"type": "chatgpt", "email": "someone@example.com", "planType": "plus"}}
TWO = {"account": {"type": "apiKey"}}
NONE = {"account": None}
reads, jobs, ran = [], [], []


def reader_of(found):
    def reader(paths):
        reads.append(1)
        return account.parse(found)
    return reader


def run_of(outcome):
    def run(paths):
        ran.append(1)
        if isinstance(outcome, BaseException):
            raise outcome
        return outcome
    return run


def restart_of(answer):
    def run(paths):
        ran.append(2)
        if isinstance(answer, BaseException):
            raise answer
        return answer
    return run


def start_raising(job):
    raise RuntimeError("no thread")


def drain(label):
    while jobs:
        jobs.pop(0)()
    say(label + " reads/ran", [len(reads), list(ran)])
    reads.clear()
    ran.clear()


def state(label, runtime):
    call(label + " offered", card.offered, runtime)
    call(label + " failed", card.failed, runtime)
    call(label + " switching", card.switching, runtime)
    call(label + " restarting", card.restarting, runtime)


# A. off: nothing read, every press refused, every argument checked first
paths, runtime, world = make(profile / "a", "account_switch")
call("A.view", card.view, runtime, reader=reader_of(ONE))
call("A.switch", card.switch, runtime, start=jobs.append, run=run_of(account.SIGNED_IN), reader=reader_of(ONE))
for argument in (None, [], "now", {}, {"now": None}, {"now": 1}, {"now": 0}, {"now": "true"}, {"now": [True]},
                 {"now": True}, {"now": False}, {"now": True, "extra": 1}):
    call("A.restart %s" % json.dumps(argument), card.restart, runtime, argument, start=jobs.append,
         run=restart_of((restarts.RESTARTED, restarts.CLOSED)))
state("A", runtime)
drain("A")
journal("A.journal", runtime)

# B. watched: read, no button, a switch refused as off; MALR passed changes nothing while watched
paths, runtime, world = make(profile / "b", "account_switch")
arm("B.arm", runtime, "account_switch", state="shadow")
for found in (ONE, TWO, NONE, None, {"account": {"type": "chatgpt"}}, {"account": {"type": "chatgpt", "email": ""}},
              {"account": {"type": "chatgpt", "email": "ab@c", "planType": "pro"}},
              {"account": {"type": "chatgpt", "email": "élève@exemple.fr", "planType": "team"}},
              {"account": {"type": "chatgpt", "email": "no-at-sign", "planType": 5}}, "garbage", []):
    call("B.view %s" % json.dumps(found, ensure_ascii=True), card.view, runtime, reader=reader_of(found))
world.measured[Measurement.MALR] = (Verdict.PASS, ENGINE)
call("B.view measured", card.view, runtime, reader=reader_of(ONE))
call("B.switch", card.switch, runtime, start=jobs.append, run=run_of(account.SIGNED_IN), reader=reader_of(ONE))
call("B.restart", card.restart, runtime, {"now": True}, start=jobs.append, run=restart_of((restarts.RESTARTED, None)))
state("B", runtime)
drain("B")
journal("B.journal", runtime)

# C. on, MALR not made, then failed, then passed on another Codex, then passed
paths, runtime, world = make(profile / "c", "account_switch")
arm("C.arm", runtime, "account_switch")
call("C.view", card.view, runtime, reader=reader_of(ONE))
call("C.switch", card.switch, runtime, start=jobs.append, run=run_of(account.SIGNED_IN), reader=reader_of(ONE))
call("C.restart", card.restart, runtime, {"now": True}, start=jobs.append, run=restart_of((restarts.RESTARTED, None)))
world.measured[Measurement.MALR] = (Verdict.FAIL, ENGINE)
call("C.view failed", card.view, runtime, reader=reader_of(ONE))
state("C failed", runtime)
world.measured[Measurement.MALR] = (Verdict.PASS, "0.1.0")
call("C.view other engine", card.view, runtime, reader=reader_of(ONE))
state("C other engine", runtime)
world.measured[Measurement.MALR] = (Verdict.FAIL, "0.1.0")
state("C failed other engine", runtime)
world.measured[Measurement.MALR] = (Verdict.PASS, ENGINE)
call("C.view passed", card.view, runtime, reader=reader_of(ONE))
state("C passed", runtime)
drain("C")
journal("C.journal", runtime)

# D. a switch for each way it can end, the card while it waits, one at a time, the restart asked after a sign-in
paths, runtime, world = make(profile / "d", "account_switch")
arm("D.arm", runtime, "account_switch")
world.measured[Measurement.MALR] = (Verdict.PASS, ENGINE)
for number, outcome in enumerate((account.CANCELLED, account.TIMED_OUT, account.FAILED, "not-an-outcome", None, 5,
                                  RuntimeError("codex gone"), account.SIGNED_IN)):
    label = "D%d" % number
    call(label + ".restart before", card.restart, runtime, {"now": False}, start=jobs.append,
         run=restart_of((restarts.RESTARTED, None)))
    call(label + ".switch", card.switch, runtime, start=jobs.append, run=run_of(outcome), reader=reader_of(TWO))
    call(label + ".switch again", card.switch, runtime, start=jobs.append, run=run_of(outcome), reader=reader_of(TWO))
    call(label + ".view waiting", card.view, runtime, reader=reader_of(ONE))
    state(label + " waiting", runtime)
    drain(label)
    call(label + ".view ended", card.view, runtime, reader=reader_of(ONE))
    state(label + " ended", runtime)
journal("D.journal", runtime)

# E. the restart: Not now, busy, each way it ends, one at a time, then nothing to restart; a start that raises
original_busy = restarts.busy
for number, (busy, answer) in enumerate((
        ((), (restarts.RESTARTED, restarts.CLOSED)),
        ((restarts.TURN_RUNNING,), (restarts.RESTARTED, restarts.ENDED)),
        ((restarts.QUEUED, restarts.RECOVERY), (restarts.SIGNED_OUT, restarts.CLOSED)),
        ((), (restarts.NOT_RUNNING, None)),
        ((), (restarts.NOT_ENDED, restarts.ENDED)),
        ((), (restarts.NOT_STARTED, "neither")),
        ((), (restarts.FAILED, None)),
        ((), ("not-an-outcome", restarts.CLOSED)),
        ((), ("only one",)),
        ((), None),
        ((), RuntimeError("no app")))):
    label = "E%d" % number
    paths, runtime, world = make(profile / ("e%d" % number), "account_switch")
    arm(label + ".arm", runtime, "account_switch")
    world.measured[Measurement.MALR] = (Verdict.PASS, ENGINE)
    restarts.busy = lambda paths, busy=busy, **unused: busy
    try:
        call(label + ".switch", card.switch, runtime, start=jobs.append, run=run_of(account.SIGNED_IN),
             reader=reader_of(ONE))
        drain(label + " switched")
        call(label + ".view asked", card.view, runtime, reader=reader_of(TWO))
        call(label + ".not now", card.restart, runtime, {"now": False}, start=jobs.append,
             run=restart_of(answer))
        call(label + ".view not now", card.view, runtime, reader=reader_of(TWO))
        call(label + ".now", card.restart, runtime, {"now": True}, start=jobs.append, run=restart_of(answer))
        call(label + ".now again", card.restart, runtime, {"now": True}, start=jobs.append, run=restart_of(answer))
        call(label + ".view restarting", card.view, runtime, reader=reader_of(TWO))
        state(label + " restarting", runtime)
        drain(label + " restarted")
        call(label + ".view ended", card.view, runtime, reader=reader_of(TWO))
        state(label + " ended", runtime)
        call(label + ".now after", card.restart, runtime, {"now": True}, start=jobs.append, run=restart_of(answer))
        drain(label + " after")
        call(label + ".view after", card.view, runtime, reader=reader_of(TWO))
        journal(label + ".journal", runtime)
    finally:
        restarts.busy = original_busy

paths, runtime, world = make(profile / "f", "account_switch")
arm("F.arm", runtime, "account_switch")
world.measured[Measurement.MALR] = (Verdict.PASS, ENGINE)
call("F.switch start raises", card.switch, runtime, start=start_raising, run=run_of(account.SIGNED_IN),
     reader=reader_of(ONE))
state("F after", runtime)
call("F.switch again", card.switch, runtime, start=jobs.append, run=run_of(account.SIGNED_IN), reader=reader_of(ONE))
drain("F")
restarts.busy = lambda paths, **unused: ()
try:
    call("F.restart start raises", card.restart, runtime, {"now": True}, start=start_raising,
         run=restart_of((restarts.RESTARTED, None)))
    state("F restart failed", runtime)
    call("F.view", card.view, runtime, reader=reader_of(TWO))
    call("F.restart again", card.restart, runtime, {"now": True}, start=jobs.append,
         run=restart_of((restarts.RESTARTED, None)))
    drain("F again")
finally:
    restarts.busy = original_busy
journal("F.journal", runtime)

# G. the busy rule as the product reads it: core's store of the home and the Codex home in use (CODEX_HOME, the profile)
import codexsim, sqlite3
from contextlib import closing
from codex_auto_resume.store import Store

if RUST:
    import rustdiff_advproxy.pipe as pipe

    def busy(paths, ok):
        return pipe.PIPE.request(0, "covadv", method="live_busy", home=str(paths.home), ok=ok)
else:
    def busy(paths, ok):
        return list(restarts.busy(paths, usage_waiting_ok=ok))


def both(label, paths):
    call(label + " ok", busy, paths, True)
    call(label + " not ok", busy, paths, False)


booted = time.time() - 7200
codex = codexsim.CodexHome(profile)
paths = config.Paths(profile / "g")
paths.ensure()
both("G.no state", paths)
store = Store(paths.state_dir)
both("G.no heartbeat", paths)
store.heartbeat(time.time(), pid=1, session_id="s", started_at=booted, ok=True, engine_state="running",
                code_version="0.6.26", booted_at=booted)
both("G.clear", paths)
count = [0]


def register(state, category=None, hold=None, cancel=False):
    count[0] += 1
    key = "%064x" % count[0]
    event = {"thread_id": "0a1b2c3d-0001-7000-8000-%012d" % count[0], "turn_id": codexsim.new_id(),
             "completed_at": 110.0, "started_at": 105.0, "ordinal": 2, "interruption_id": key, "reset_at": 150.0,
             "limit_type": "codex.primary", "uncertain": True}
    if category is not None:
        event["category"] = category
    store.register(event, 111.0, state=state, hold=hold)
    if cancel:
        with closing(sqlite3.connect(str(Path(paths.state_dir) / "state.sqlite"))) as db:
            db.execute("UPDATE interruptions SET cancel_requested=1 WHERE interruption_id=?", (key,))
            db.commit()


register("waiting_reset", category="usage_limit")
both("G.usage waiting", paths)
register("waiting_reset", category="usage_limit", hold="account_changed")
both("G.usage waiting held", paths)
register("waiting_reset", category="server_5xx", cancel=True)
both("G.cancel requested", paths)
register("waiting_reset", category="server_5xx")
both("G.server error waiting", paths)
thread = codexsim.new_id()
codex.add_thread(thread)
codex.add_turn(thread, status="inProgress", started=int(booted - 86400))
both("G.turn before boot", paths)
codex.add_turn(thread, status="inProgress", started=int(booted + 60))
both("G.turn running", paths)
other = codexsim.new_id()
codex.add_thread(other)
queue_id = codex.enqueue(other, "a message of the user's")
with closing(sqlite3.connect(str(profile / "queue_1.sqlite"))) as db:
    db.execute("UPDATE queued_items SET created_at_ms=? WHERE id=?", (int((booted + 120) * 1000), queue_id))
    db.commit()
both("G.queued", paths)
store.heartbeat(time.time(), pid=1, session_id="s", started_at=booted, ok=True, engine_state="running",
                code_version="0.6.26", booted_at=None)
both("G.no boot time", paths)
store.close()
broken = config.Paths(profile / "h")
broken.ensure()
(Path(broken.state_dir) / "state.sqlite").write_bytes(b"not a database at all" * 64)
both("G.damaged state", broken)
'''


def scenario_script(group: str, rust: bool) -> str:
    return (PRELUDE_RUST if rust else PRELUDE_PYTHON) + COMMON + GROUPS[group]


def advserve() -> Path:
    named = os.environ.get("CODEX_AR_ADVSERVE_EXE")
    if named:
        return Path(named)
    target = advref.target_dir()
    release = target / "release" / "examples" / "advserve.exe"
    debug = target / "debug" / "examples" / "advserve.exe"
    return release if release.is_file() or not debug.is_file() else debug


def run(group: str, rust: bool) -> tuple:
    """(the lines printed, stderr's tail, the exit code) of one lane of `group`."""
    # sys.argv[1:]: the shim and advserve (read by the Rust prelude alone) and this checkout's tests/ (both lanes)
    arguments = (str(SHIM), str(advserve()), str(TESTS))
    done = advref.run(scenario_script(group, rust), *arguments, timeout=1800, private_temp=True)
    return (done.stdout.decode("utf-8", "replace").splitlines(), done.stderr.decode("utf-8", "replace")[-4000:],
            done.returncode)
