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
# `system` resolves to what this variable says on both sides: car-platform reads no Windows UI language (advsurface.py)
os.environ["CODEX_AUTO_RESUME_LANG"] = "de"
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
        world.measured[Measurement.MALR] = (Verdict.FAIL, ENGINE)
        call(label + ".view asked, no button", card.view, runtime, reader=reader_of(TWO))
        world.measured[Measurement.MALR] = (Verdict.PASS, ENGINE)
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
        call(label + ".switch again", card.switch, runtime, start=jobs.append, run=run_of(account.FAILED),
             reader=reader_of(ONE))
        call(label + ".view switching again", card.view, runtime, reader=reader_of(TWO))
        drain(label + " switched again")
        call(label + ".view switched again", card.view, runtime, reader=reader_of(TWO))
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

# H. the card's rows with the watcher's own reading of the account in use (control/autoswitch.rs meters): every kind
# of `read_at` the reading can hold - a bool among them, which v0.6.26 takes as a number (no bridge command reaches
# meters with a reading of the test's own: advserve's covadv `meters` over the forwarded Profiles)
from codex_auto_resume_advanced import profiles
from codex_auto_resume_advanced.control import autoswitch as accounts_card

paths, runtime, world = make(profile / "h", "account_switch")
store = profiles.Profiles(paths.home, seal=lambda data: b"s" + bytes(data), open_=lambda blob: bytes(blob)[1:],
                          clock=lambda: NOW)
names = {}
for name in ("one", "two"):
    names[store.save(json.dumps({"fixture": name}).encode("utf-8"), name + "@example.com", "plus")] = name
in_use = [key for key, name in names.items() if name == "one"][0]
store.update(in_use, seen_at=int(NOW))
WINDOWS = [{"bucket": "codex", "window": "primary", "used_percent": 92.0, "window_minutes": 300, "reset_at": NOW + 4200},
           {"bucket": "codex", "window": "secondary", "used_percent": 48.0, "window_minutes": 10080,
            "reset_at": NOW + 3 * 86400}]
if RUST:
    def meters_of(usage):
        return pipe.PIPE.request(runtime._session, "covadv", method="meters", store=store._session, now=NOW,
                                 usage=usage)
else:
    def meters_of(usage):
        return accounts_card.meters(None, store, {}, NOW, usage=usage)


def card_rows(usage):
    found = dict(meters_of(usage))
    # the ids are random (secrets.token_hex), and the rows come in their order: named and sorted here
    found["profiles"] = sorted((dict(row, id=names.get(row["id"], row["id"])) for row in found["profiles"]),
                               key=lambda row: str(row["id"]))
    found["candidate_id"] = names.get(found.get("candidate_id"), found.get("candidate_id"))
    return found


for read_at in (True, False, NOW - 30, int(NOW) - 30, NOW - 30.75, None, "yesterday", [NOW]):
    call("H.read_at %r" % (read_at,), card_rows, {"read_at": read_at, "windows": WINDOWS})
call("H.no windows", card_rows, {"read_at": True})
call("H.empty", card_rows, {})
'''


# ---------------------------------------------------------------- 3. the remote cards: the local API's and Telegram's
GROUPS["remote"] = r"""
from codex_auto_resume_advanced.control import remote
from codex_auto_resume_advanced.courier import keep, resident
from codex_auto_resume_advanced.credentials import SecretError

INK = "covadv-bearer-" + "b" * 30


class ApiSecrets:
    def __init__(self, token):
        self.token = token

    def read(self, capability, name):
        if isinstance(self.token, BaseException):
            raise self.token
        return self.token

    def write(self, capability, name, secret):
        if isinstance(self.token, BaseException):
            raise self.token
        self.token = secret


class PushSecrets:
    def __init__(self, **kept):
        self.kept = dict(kept)

    def read(self, capability, name):
        found = self.kept.get(name)
        if isinstance(found, BaseException):
            raise found
        return found

    def write(self, capability, name, secret):
        self.kept[name] = secret

    def delete(self, capability, name):
        return self.kept.pop(name, None) is not None


def api(label, runtime, secrets, **options):
    for copy, host, copy_token in ((False, None, False), (True, None, False), (True, "10.0.0.7", False),
                                   (True, "10.0.0.9", False), (True, "", False), (False, None, True),
                                   (1, None, "yes")):
        call("%s copy=%r host=%r token=%r" % (label, copy, host, copy_token), remote.api_view, runtime,
             copy=copy, host=host, copy_token=copy_token, secrets=secrets, **options)


ADDRESSES = lambda: ["192.168.1.20", "10.0.0.7"]

# A. no local_api in the registry; then off with every kind of token
paths, runtime, world = make(profile / "ra", "push_notices", "telegram_remote")
call("RA.api unknown", remote.api_view, runtime, secrets=ApiSecrets(INK))
paths, runtime, world = make(profile / "rb", "local_api", "local_api_actions", "local_api_lan")
for token in (None, "", INK, 5, SecretError("locked")):
    call("RB.off %s" % type(token).__name__, remote.api_view, runtime, secrets=ApiSecrets(token),
         running=lambda runtime: True)
call("RB.port off", remote.port, runtime)
call("RB.token new off", remote.api_token_new, runtime, secrets=ApiSecrets(None))
# B. on: every state word, the stamps the resident leaves, the port, the network, copy only while it runs
arm("RB.arm", runtime, "local_api")
for running, watcher in ((False, False), (False, True), (True, False)):
    api("RB.on running=%r watcher=%r" % (running, watcher), runtime, ApiSecrets(INK),
        running=lambda runtime, running=running: running, watcher=lambda runtime, watcher=watcher: watcher)
say("RB.stamp taken", runtime.state.stamp("local_api", resident.TAKEN, int(NOW)))
api("RB.taken", runtime, ApiSecrets(INK), running=lambda runtime: True, watcher=lambda runtime: True)
world.now = NOW + 5
say("RB.stamp bound", runtime.state.stamp("local_api", resident.BOUND, int(NOW + 5)))
api("RB.bound", runtime, ApiSecrets(INK), running=lambda runtime: True, watcher=lambda runtime: True)
# bound and taken in the same second: running; taken after: the port is taken; bound again after that: running
for stamp, at in ((resident.TAKEN, NOW + 5), (resident.TAKEN, NOW + 6), (resident.BOUND, NOW + 7)):
    say("RB.stamp %s %d" % (stamp, at - NOW), runtime.state.stamp("local_api", stamp, int(at)))
    api("RB.%s %d" % (stamp, at - NOW), runtime, ApiSecrets(INK), running=lambda runtime: True,
        watcher=lambda runtime: True)
for token in ("", 5, SecretError("locked")):
    call("RB.bound token %s" % type(token).__name__, remote.api_view, runtime, copy=True, copy_token=True,
         secrets=ApiSecrets(token), running=lambda runtime: True)
generation = runtime.state.meta()["generation"]
call("RB.set port", runtime.arming.set_option, "local_api", "api_port", 8123, generation=generation, actor="dashboard")
call("RB.port", remote.port, runtime)
arm("RB.arm lan", runtime, "local_api_lan")
api("RB.lan", runtime, ApiSecrets(INK), running=lambda runtime: True, addresses=ADDRESSES)
for key, value in zip(resident.LAN_KEYS, ("192.168.1.20", "not-an-address", "10.0.0.7", "300.1.1.1")):
    runtime.state.stamp("local_api", key, value)
call("RB.recorded", remote.recorded_addresses, runtime)
api("RB.lan recorded", runtime, ApiSecrets(INK), running=lambda runtime: True)
arm("RB.arm actions", runtime, "local_api_actions")
call("RB.actions", remote.api_view, runtime, secrets=ApiSecrets(INK), running=lambda runtime: True)
fresh = ApiSecrets(None)
made = remote.api_token_new(runtime, secrets=fresh, running=lambda runtime: True)
# the token is random on each lane: its length and where the copy address carries it, not the token itself
say("RB.token new", [sorted(made), len(fresh.token or ""), (made.get("copy_url") or "").replace(fresh.token or "?", "<token>")])
api("RB.after new", runtime, ApiSecrets(INK), running=lambda runtime: True)
call("RB.token new refused", remote.api_token_new, runtime, secrets=ApiSecrets(SecretError("locked")))
arm("RB.watch", runtime, "local_api", state="shadow")
api("RB.watched", runtime, ApiSecrets(INK), running=lambda runtime: True)

# C. Telegram's pairing as the remote card reads it
paths, runtime, world = make(profile / "rc", "local_api")
call("RC.pair unknown", remote.pair_state, runtime, secrets=PushSecrets())
paths, runtime, world = make(profile / "rd", "push_notices", "telegram_remote", "telegram_continue")
call("RD.off", remote.pair_state, runtime, secrets=PushSecrets(telegram_token="bot", telegram_chat="42"))
arm("RD.arm push", runtime, "push_notices")
arm("RD.arm telegram", runtime, "telegram_remote")
KEPT = ({}, {"telegram_token": "bot"}, {"telegram_token": ""}, {"telegram_token": "bot", "telegram_chat": "42"},
        {"telegram_token": "bot", "telegram_chat": "42", "telegram_chat_name": "Night shift"},
        {"telegram_token": "bot", "telegram_chat": "42", "telegram_chat_name": SecretError("locked")},
        {"telegram_token": SecretError("locked"), "telegram_chat": "42"},
        {"telegram_chat": "42"})
for number, kept in enumerate(KEPT):
    for running, watcher in ((True, True), (False, True), (False, False)):
        call("RD.%d running=%r watcher=%r" % (number, running, watcher), remote.pair_state, runtime,
             secrets=PushSecrets(**kept), running=lambda runtime, running=running: running,
             watcher=lambda runtime, watcher=watcher: watcher)
keep.begin_pairing(runtime.state, "123456", NOW)
for at in (NOW, NOW + keep.PAIR_SECONDS - 1, NOW + keep.PAIR_SECONDS, NOW + keep.PAIR_SECONDS + 1):
    world.now = at
    call("RD.pairing at %+d" % (at - NOW), remote.pair_state, runtime,
         secrets=PushSecrets(telegram_token="bot", telegram_chat="42"), running=lambda runtime: True,
         watcher=lambda runtime: True)
arm("RD.arm continue", runtime, "telegram_continue")
call("RD.continue", remote.pair_state, runtime, secrets=PushSecrets(telegram_token="bot"),
     running=lambda runtime: True, watcher=lambda runtime: True)
"""


# ---------------------------------------------------------------- 3b. the courier card: what it shows, what it keeps
GROUPS["courier"] = r"""
from codex_auto_resume_advanced.control import courier as card
from codex_auto_resume_advanced.credentials import SecretError

BOT = "123456789:" + "A" * 35


class PushSecrets:
    def __init__(self, fail=None, **kept):
        self.kept, self.fail, self.calls = dict(kept), fail, []

    def read(self, capability, name):
        self.calls.append(["read", capability, name])
        if self.fail == "read":
            raise SecretError("locked")
        return self.kept.get(name)

    def write(self, capability, name, secret):
        self.calls.append(["write", capability, name])
        if self.fail == "write":
            raise SecretError("locked")
        self.kept[name] = secret

    def delete(self, capability, name):
        self.calls.append(["delete", capability, name])
        if self.fail == "delete":
            raise SecretError("locked")
        return self.kept.pop(name, None) is not None


def kept(label, secrets):
    say(label + " kept", {name: (value if name != "smtp" else json.loads(value)) for name, value in
                          sorted(secrets.kept.items())})


paths, runtime, world = make(profile / "ca", "local_api")
call("CA.view unknown", card.view, runtime, secrets=PushSecrets())
call("CA.save unknown", card.save, runtime, {"channel": "ntfy", "url": "https://ntfy.sh/x"}, secrets=PushSecrets())
paths, runtime, world = make(profile / "cb", "push_notices", "telegram_remote", "status_feed")
for secrets in (PushSecrets(), PushSecrets(ntfy_url="https://ntfy.sh/x", telegram_token=BOT),
                PushSecrets(telegram_token=BOT, telegram_chat="42", smtp="{}", webhook_url="https://h.example/"),
                PushSecrets(fail="read", telegram_token=BOT)):
    call("CB.view off", card.view, runtime, secrets=secrets)
call("CB.save off", card.save, runtime, {"channel": "ntfy", "url": "https://ntfy.sh/x"}, secrets=PushSecrets())
arm("CB.arm", runtime, "push_notices")
SAVES = [
    {}, {"channel": None}, {"channel": 5}, {"channel": "pigeon"}, {"channel": "NTFY", "url": "https://ntfy.sh/x"},
    {"channel": "ntfy", "url": "https://ntfy.sh/covadv-topic"}, {"channel": "ntfy", "url": "http://ntfy.sh/x"},
    {"channel": "ntfy", "url": ""}, {"channel": "ntfy", "url": None}, {"channel": "ntfy", "url": "javascript:alert(1)"},
    {"channel": "ntfy", "url": "https://ntfy.sh/\u00fcber"}, {"channel": "ntfy", "url": "https://ntfy.sh/a b"},
    {"channel": "ntfy", "url": "https://" + "a" * 3000 + ".example/"}, {"channel": "ntfy", "url": "https://127.0.0.1/x"},
    {"channel": "ntfy", "url": "https://ntfy.sh:99999/x"}, {"channel": "ntfy", "url": "https://user:pw@ntfy.sh/x"},
    {"channel": "webhook", "url": "https://hooks.example/in"}, {"channel": "webhook", "url": "https://hooks.example/in",
                                                                "token": "s3cr3t-token"},
    {"channel": "webhook", "url": "https://hooks.example/in", "token": ""},
    {"channel": "webhook", "url": "https://hooks.example/in", "token": "has space"},
    {"channel": "webhook", "url": "https://hooks.example/in", "token": 5},
    {"channel": "webhook", "url": "bad", "token": "fine"},
    {"channel": "telegram", "token": BOT}, {"channel": "telegram", "token": "123:short"},
    {"channel": "telegram", "token": None}, {"channel": "telegram", "pair": "yes", "token": BOT},
    {"channel": "email", "host": "smtp.example.com", "port": 587, "user": "me", "password": "pw",
     "from": "me@example.com", "to": "you@example.com"},
    {"channel": "email", "host": "smtp.example.com", "port": 25, "user": "me", "password": "pw",
     "from": "me@example.com", "to": "you@example.com"},
    {"channel": "email", "host": "smtp.example.com", "port": "587", "user": "me", "password": "pw",
     "from": "me@example.com", "to": "you@example.com"},
    {"channel": "email", "host": "localhost", "port": 465, "user": "me", "password": "pw",
     "from": "me@example.com", "to": "you@example.com"},
    {"channel": "email", "host": "smtp.example.com", "port": 465, "user": "me", "password": "p w",
     "from": "me", "to": "you@example.com"},
    {"channel": "email", "host": "smtp.example.com", "port": 465, "user": "me", "password": "pw",
     "from": "me@example.com"},
]
for number, argument in enumerate(SAVES):
    secrets = PushSecrets(telegram_chat="42", telegram_chat_name="Night shift", webhook_token="old")
    call("CB.save %d" % number, card.save, runtime, argument, secrets=secrets)
    kept("CB.save %d" % number, secrets)
for fail in ("write", "delete"):
    for argument in ({"channel": "ntfy", "url": "https://ntfy.sh/x"},
                     {"channel": "webhook", "url": "https://hooks.example/in"}, {"channel": "telegram", "token": BOT}):
        call("CB.save fails %s %s" % (fail, argument["channel"]), card.save, runtime, argument,
             secrets=PushSecrets(fail=fail))
generation = runtime.state.meta()["generation"]
for option in ("ntfy", "telegram"):
    generation = runtime.state.meta()["generation"]
    call("CB.option " + option, runtime.arming.set_option, "push_notices", option, 1, generation=generation,
         actor="dashboard")
call("CB.view on", card.view, runtime, secrets=PushSecrets(ntfy_url="https://ntfy.sh/x", telegram_token=BOT,
                                                           telegram_chat="42"))
starts = []
for number, (secrets, start) in enumerate(((PushSecrets(), lambda paths, word: starts.append(word) or True),
                                           (PushSecrets(telegram_token=BOT), lambda paths, word: starts.append(word) or False),
                                           (PushSecrets(telegram_token=BOT), lambda paths, word: starts.append(word) or True))):
    found = card.save(runtime, {"channel": "telegram", "pair": True}, secrets=secrets, start=start)
    shown = dict(found)
    if isinstance(shown.get("code"), str):
        shown["code"] = "digits" if len(shown["code"]) == 6 and shown["code"].isdigit() else shown["code"]
    say("CB.pair %d" % number, [shown, list(starts)])
    starts.clear()
    call("CB.view pairing %d" % number, card.view, runtime, secrets=secrets)
world.now = NOW + 1000
call("CB.view pairing over", card.view, runtime, secrets=PushSecrets(telegram_token=BOT))
"""


# ---------------------------------------------------------------- 4. usage: the wrap-up's previews on the wordings page
GROUPS["usage"] = r"""
from codex_auto_resume_advanced.vocabulary import OptionKey, WordingKey

paths, runtime, world = make(profile / "ua", "usage_meter", "usage_wrap_up")
call("UA.meter view", runtime.arming.wordings_view, "usage_meter")
call("UA.unknown view", runtime.arming.wordings_view, "nothing_here")
call("UA.fresh", runtime.arming.wordings_view, "usage_wrap_up")
arm("UA.arm meter", runtime, "usage_meter")
arm("UA.arm wrap", runtime, "usage_wrap_up")
call("UA.armed", runtime.arming.wordings_view, "usage_wrap_up")
READINGS = [
    [{"bucket": "codex", "window_minutes": 300, "used_percent": 91.5, "reset_at": int(NOW) + 1800}],
    [{"bucket": "codex", "window_minutes": 300, "used_percent": 97, "reset_at": int(NOW) - 5},
     {"bucket": "codex", "window_minutes": 10080, "used_percent": 42.25, "reset_at": int(NOW) + 86400 * 3}],
    [{"bucket": "codex", "window_minutes": 10080, "used_percent": 100.0, "reset_at": int(NOW)},
     {"bucket": "other", "window_minutes": 300, "used_percent": 12.0, "reset_at": int(NOW) + 60},
     {"bucket": "codex", "window_minutes": 60, "used_percent": 50.0, "reset_at": int(NOW) + 60}],
    [{"bucket": "codex", "window_minutes": 300, "used_percent": 0, "reset_at": int(NOW) + 17999}],
    [],
]
# the proxy's wordings view asks the reference's previews through its `usage_previews` edge, so each view is followed
# by car-adv's own engine::usage::previews over the same state and clock (advserve's covadv `previews`)
if RUST:
    import rustdiff_advproxy.pipe as pipe

    def own_previews(now):
        return pipe.PIPE.request(runtime._session, "covadv", method="previews", now=now,
                                 catalogs=str(statement.DIRECTORY))
else:
    from codex_auto_resume_advanced.engine import usage as usage_engine

    def own_previews(now):
        return [[window, words] for window, words in usage_engine.previews(runtime.state, now).items()]


def view(label):
    call(label, runtime.arming.wordings_view, "usage_wrap_up")
    call(label + " own", own_previews, world.now)


for number, reading in enumerate(READINGS):
    call("UA.save %d" % number, runtime.state.save_meter, reading, at=NOW)
    view("UA.previews %d" % number)
# a reset in the clock's own second is over (`reset_at > now`); a second before, the window is live
call("UA.save edge", runtime.state.save_meter, [
    {"bucket": "codex", "window_minutes": 300, "used_percent": 88.0, "reset_at": int(NOW) + 60},
    {"bucket": "codex", "window_minutes": 10080, "used_percent": 66.0, "reset_at": int(NOW) + 3600}], at=NOW)
for later in (59, 60, 3599, 3600, 3601):
    world.now = NOW + later
    view("UA.edge +%d" % later)
world.now = NOW + 0.5
view("UA.edge +0.5")
world.now = NOW
from codex_auto_resume_advanced.engine import wrapwords
OPTIONS = [(OptionKey.STOP_WORDS_FIVE_HOUR, 99), (OptionKey.WRAP_FIVE_HOUR, 97), (OptionKey.WRAP_WEEKLY, 75),
           (OptionKey.WRAP_STYLE, 1), (OptionKey.WRAP_RESET_TIME, wrapwords.OFF), (OptionKey.WRAP_STYLE, 3),
           (OptionKey.WRAP_STYLE, wrapwords.CUSTOM_STYLE), (OptionKey.WRAP_STYLE, "nonsense")]
for key, value in OPTIONS:
    generation = runtime.state.meta()["generation"]
    call("UA.set %s=%r" % (key, value), runtime.arming.set_option, "usage_wrap_up", str(key), value,
         generation=generation, actor="dashboard")
    view("UA.after %s=%r" % (key, value))
for key, words in ((WordingKey.WRAP_CUSTOM_FIVE_HOUR, "Wrap up: {percent}% of the {window}, stop at {stop_at}, resets {reset}."),
                   (WordingKey.WRAP_CUSTOM_WEEKLY, "Weekly \u00fcber {used}"), (WordingKey.WRAP_CUSTOM_FIVE_HOUR, None)):
    generation = runtime.state.meta()["generation"]
    call("UA.wording %s" % key, runtime.arming.set_wording, "usage_wrap_up", str(key), words, generation=generation,
         actor="dashboard")
    view("UA.with wording %s" % key)
for language in ("de", "ko", "zz", None):
    Path(paths.settings_file).write_text(json.dumps({"continuation_language": language, "language": language}),
                                         encoding="utf-8")
    view("UA.language %s" % language)
Path(paths.settings_file).write_text("{not json", encoding="utf-8")
view("UA.damaged settings")
world.now = NOW + 7 * 86400
view("UA.a week later")
"""


# ---------------------------------------------------------------- 2. push_notices' P20: what is written to the outbox
GROUPS["push"] = r"""
from codex_auto_resume.domain.plug import Point
from codex_auto_resume_advanced import plug as advanced
from codex_auto_resume_advanced.vocabulary import OptionKey

paths = config.Paths(profile / "pa")
paths.ensure()
world = World(SHIPPED["push_notices"])
made = advanced.AdvancedPlug(paths, registry=Registry(world.definitions), clock=lambda: world.now,
                             policy=lambda: policy.NONE, view=world.view, measured=lambda: world.measured,
                             catalogs=statement.CATALOGS)
runtime = made.runtime
code = runtime._code_of(SHIPPED["push_notices"])
paused, launched = [False], []
code._paused = lambda paths: paused[0]
code._launch = lambda paths, now: launched.append(now)


def rows(label):
    with runtime.state._read() as connection:
        if connection is None:
            say(label, [])
            return
        say(label, [[row["channel"], row["event"], row["category"], row["alias"], row["state"], row["at"], row["tries"]]
                    for row in connection.execute("SELECT * FROM outbox ORDER BY item_id")])


def tell(label, facts):
    try:
        wants = made.wants(Point.NOTICE)
        found = made.notice(facts) if wants else "not wanted"
    except Exception as error:
        print(label + " RAISED " + type(error).__name__, flush=True)
        return
    say(label, [wants, found])


def told(kind="resumed", category="usage_limit", index=3, **more):
    return dict({"kind": kind, "category": category, "alias_index": index, "at": NOW}, **more)


tell("PA.off", told())
arm("PA.watch", runtime, "push_notices", state="shadow")
tell("PA.watched no channel", told())
for channel in ("ntfy", "telegram"):
    call("PA.channel " + channel, runtime.state.set_option, "push_notices", str(OptionKey(channel)), 1,
         generation=runtime.state.meta()["generation"], actor="dashboard")
runtime.states(fresh=True)
tell("PA.watched", told())
arm("PA.arm", runtime, "push_notices")
# paused, or not told (anything but False): nothing is written
for value in (True, None, "no"):
    paused[0] = value
    tell("PA.paused %r" % (value,), told())
paused[0] = False
for number, facts in enumerate((
        told(), told("interruption"), told("interruption", "network_transient"), told("failed", None),
        told("stopped", 5), told("needs_you", index=0), told("restarted", index=10000), told("memory_stopped", index=True),
        told("resumed", index=2.0), told("resumed", at=True), told("resumed", at=False), told("resumed", at=5),
        told("resumed", at=NOW + 0.25), told("resumed", at="soon"), told("resumed", at=None), told("update_offered"),
        told("starting"), told(None), told(3), {"kind": "resumed"}, {}, None, [], "resumed",
        told("resumed", category="über", index=9999))):
    tell("PA.%d" % number, facts)
rows("PA.rows")
call("PA.events", runtime.state.set_option, "push_notices", str(OptionKey.PUSH_EVENTS), 0,
     generation=runtime.state.meta()["generation"], actor="dashboard")
tell("PA.no events", told())
rows("PA.rows after")
say("PA.launched", launched)
"""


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
