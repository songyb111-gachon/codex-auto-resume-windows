"""`measure.run` as car-adv's (seat proxy4b2, advserve `p4b2` call `measure.run`, examples/advserve/ops_proxy4b2.rs): the
reference's signature, every hand the test passes asked back here - its session factory and the sessions it makes, the
launcher, the backend's `app_identity`/`loaded`, `cli`, `ipc`, the named hands - and the run's world: the reference
module's `time` and `uuid` as the test stands (a patched `time.sleep` is what car-adv sleeps by), its `clock` for the
record's `recorded_at`, and the module's timing constants as the test patched them. Core's readers of this PC (the
Restart Manager's lock holders, the process inventory) are the reference's functions as the test stands, asked only on
a scratch path; a backend's Codex home outside the scratch tree is refused before anything runs.

Not forwarded (they stay the reference's): `complete` and the private helpers a test calls by name (one it patches is
asked back: proxy4b3_helpers). The `codex_restart` hand (MALR) is asked as `restart` (seat proxy5c2): its `read`
callback crosses back into car-adv as the nested call `p4b2` `malr_read` with the ask's token, served by the asking frame.
"""
from __future__ import annotations

import importlib
import inspect
import json
import sys

from .pipe import PIPE, plain

MODULE = "codex_auto_resume_advanced.measure"
# car-adv's `Timing` field -> the reference's constant (tests/rustdiff/advmeasure.py TIMING)
TIMING = {"m2b_queue": "_M2B_QUEUE_SECONDS", "m2b_poll": "_M2B_POLL_SECONDS", "m6_turn": "_M6_TURN_SECONDS",
          "m6_interrupt": "_M6_INTERRUPT_SECONDS", "m6_poll": "_M6_POLL_SECONDS", "mu_spacing": "_MU_SPACING",
          "m4_turn": "_M4_TURN_SECONDS", "m4_note": "_M4_NOTE_SECONDS", "mc1_queue": "_MC1_QUEUE_SECONDS",
          "mc1_start": "_MC1_START_SECONDS", "mc2": "_MC2_SECONDS", "mc2_poll": "_MC2_POLL_SECONDS",
          "mqp_add": "_MQP_ADD_SECONDS", "mqg_settle": "_MQG_SETTLE_SECONDS", "mqo_open": "_MQO_OPEN_SECONDS",
          "mqo_find": "_MQO_FIND_SECONDS", "mopen": "_MOPEN_SECONDS", "mopen_poll": "_MOPEN_POLL_SECONDS",
          "mal": "_MAL_SECONDS", "mal_poll": "_MAL_POLL_SECONDS", "msteer_look": "_MSTEER_LOOK_SECONDS",
          "msteer_poll": "_MSTEER_POLL_SECONDS", "manchor_gap": "_MANCHOR_GAP"}


def _module():
    """The reference's `measure` module. The reference imports it only where a measurement runs
    (`runtime.run_measurement`'s `from . import measure`), after `surfaces.measure` has refused a bad request, so a
    runtime of car-adv's asked first (the bridge's `measure MZ`, Integration 16; the surfaces' `measure` command, seat
    beta1: advsurface's part 1 raised KeyError) finds it not yet loaded: import it then, through the shim as the
    reference's own import would."""
    found = sys.modules.get(MODULE)
    if found is None:
        found = importlib.import_module(MODULE)
    return found


def _reference_run():
    found = _module().run
    return getattr(found, "__advproxy_reference__", None) or found


class _Asker:
    """The test's side of one run: car-adv's questions answered by the hands the test passed."""

    def __init__(self, clock, factory, launcher, backend, cli, ipc, hands):
        self.clock, self.factory, self.launcher, self.backend = clock, factory, launcher, backend
        self.cli, self.ipc, self.hands = cli, ipc, hands
        self.objects, self.entered = {}, {}
        self.thrown = {}
        self.number = None

    # -------------------------------------------------- the answers
    def answer(self, line):
        name = line["name"]
        try:
            value = getattr(self, "_" + name)(line)
        except BaseException as error:     # noqa: BLE001 - the test's raise, said to car-adv by class
            self.thrown[type(error).__name__] = error
            from codex_auto_resume.codex.errors import AdapterError
            adapter = isinstance(error, AdapterError)
            code = getattr(error, "code", None)
            return {"raised": type(error).__name__, "adapter": adapter,
                    "method": getattr(error, "method", None) if hasattr(error, "method") else None,
                    "code": code if isinstance(code, int) and not isinstance(code, bool) else None}
        return {"value": plain(value)}

    def _time(self, line):
        return _module().time.time()

    def _monotonic(self, line):
        return _module().time.monotonic()

    def _sleep(self, line):
        _module().time.sleep(line["seconds"])

    def _uuid4(self, line):
        return str(_module().uuid.uuid4())

    def _clock(self, line):
        return self.clock()

    def _open(self, line):
        keywords = {}
        if line.get("home") is not None:
            keywords["home"] = line["home"]
        if line.get("config") is not None:
            keywords["config"] = [tuple(pair) for pair in line["config"]]
        from codex_auto_resume_advanced.vocabulary import Measurement
        made = self.factory(Measurement(line["measurement"]), **keywords)
        number = len(self.objects) + 1
        self.objects[number] = made
        return number

    def _session(self, line):
        number = line["object"]
        made = self.entered.get(number, self.objects[number])
        method, args = line["method"], list(line.get("args") or [])
        if method == "__enter__":
            # `with ctx.open() as session`: what `__enter__` answers is the session the probe calls
            self.entered[number] = self.objects[number].__enter__()
            return None
        if method == "__exit__":
            self.objects[number].__exit__(None, None, None)
            return None
        if method == "drain_events":
            return list(made.drain_events())
        return getattr(made, method)(*args)

    def _launcher(self, line):
        return self.launcher()

    def _ipc(self, line):
        return self.ipc()

    def _cli(self, line):
        return self.cli(tuple(line["arguments"]))

    def _hand(self, line):
        name, args = line["hand"], list(line.get("args") or [])
        if name == "scratch_cli" and len(args) == 2:
            # the reference's `self._hand("scratch_cli", home, tuple(arguments))`: a Path and a tuple
            from pathlib import Path
            args = [Path(args[0]) if isinstance(args[0], str) else args[0],
                    tuple(args[1]) if isinstance(args[1], list) else args[1]]
        return self.hands[name](*args)

    def _restart(self, line):
        # seat proxy5c2: MALR's `ctx._hand("codex_restart", getattr(ctx.backend, "codex_home", None), read)`; `read()` is
        # car-adv's probe read, asked back with this ask's token
        number, token = self.number, line["token"]

        def read():
            return PIPE.request(number, "p4b2", method="malr_read", token=token)
        return self.hands["codex_restart"](getattr(self.backend, "codex_home", None), read)

    def _app_identity(self, line):
        return self.backend.app_identity()

    def _loaded(self, line):
        return self.backend.loaded(line["thread"], line["identity"])

    def _resource_users(self, line):
        from pathlib import Path
        from codex_auto_resume import windows
        from codex_auto_resume.win import inventory
        from . import worlds
        reader = worlds._patched(inventory, "resource_users") or windows.resource_users
        return [dict(each) if isinstance(each, dict) else each for each in reader(Path(line["path"]))]

    def _helper(self, line):
        # seat proxy4b3: a private helper the test replaced (proxy4b3_helpers)
        from . import proxy4b3_helpers
        return proxy4b3_helpers.answer(line)

    def _holder_kind(self, line):
        from codex_auto_resume.codex import pairing
        if not line.get("has_codex_exe"):
            pairing.inventory()
            raise AttributeError("codex_exe")
        return bool(pairing.session_kind(pairing.inventory(), line["user"], line["codex_exe"]))

    # -------------------------------------------------- what car-adv raised
    def raised(self, reply):
        name, message = reply.get("raised"), reply.get("message") or ""
        if name in self.thrown:
            return self.thrown[name]
        module = _module()
        from codex_auto_resume_advanced import evidence
        from codex_auto_resume_advanced.codex import protocol
        if name == "EvidenceUnavailable":
            return module.EvidenceUnavailable(message)
        if name == "EvidenceError":
            return evidence.EvidenceError(message)
        if name == "SessionRefused":
            return protocol.SessionRefused(message)
        made = __builtins__.get(name) if isinstance(__builtins__, dict) else getattr(__builtins__, name, None)
        if isinstance(made, type) and issubclass(made, BaseException):
            return made(message) if message else made()
        from codex_auto_resume.codex import errors
        found = getattr(errors, name, None)
        if isinstance(found, type) and issubclass(found, BaseException):
            try:
                said = json.loads(message) if message.startswith("{") else {}
            except ValueError:
                said = {}
            error = found("protocol_request_failed")
            if "method" in said:
                error.method = said["method"]
            error.code = said.get("code")
            return error
        return RuntimeError("%s: %s" % (name, message))


def _takes(factory, name) -> bool:
    try:
        return name in inspect.signature(factory).parameters
    except (TypeError, ValueError):
        return False


def _backend(backend):
    if backend is None:
        return None
    from .proxy4b2_worlds import scratch
    try:
        version = backend.engine_version
    except Exception:     # noqa: BLE001 - the reference's `_versions` reads it under `except Exception`
        version = None
    home = getattr(backend, "codex_home", None)
    if home is not None and not scratch(home):
        raise RuntimeError("the advanced proxy runs no measurement over a Codex home outside the scratch tree")
    return {"engine_version": plain(version), "codex_home": None if home is None else str(home),
            "app_identity": callable(getattr(backend, "app_identity", None)),
            "loaded": callable(getattr(backend, "loaded", None)),
            "has_codex_exe": hasattr(backend, "codex_exe"),
            "codex_exe": plain(getattr(backend, "codex_exe", None))}


def measure_run(measurement, *, session_factory=None, launcher=None, backend=None, versions=None, clock=None,
                directory=None, thread=None, may_spend=False, cli=None, ipc=None, hands=None) -> dict:
    module = _module()
    from codex_auto_resume_advanced.vocabulary import Measurement
    measurement = Measurement(measurement)
    if clock is None:
        clock = (_reference_run().__kwdefaults__ or {}).get("clock") or module.time.time
    if directory is None:
        from codex_auto_resume_advanced import evidence
        directory = evidence.DEFAULT_DIRECTORY
    hands = dict(hands or {})
    from codex_auto_resume import config
    getter = getattr(sys, "getwindowsversion", None)
    windows = None
    if getter is not None:
        running = getter()
        windows = "%d.%d.%d" % (running.major, running.minor, running.build)
    asker = _Asker(clock, session_factory, launcher, backend, cli, ipc, hands)
    number = PIPE.session(asker)
    asker.number = number
    timing = {field: getattr(module, name) for field, name in TIMING.items() if hasattr(module, name)}
    found = PIPE.request(
        number, "p4b2", method="measure.run", asker=number, measurement=str(measurement),
        session_factory=session_factory is not None,
        takes_home=session_factory is not None and _takes(session_factory, "home"),
        takes_config=session_factory is not None and _takes(session_factory, "config"),
        launcher=launcher is not None, ipc=ipc is not None, cli=cli is not None,
        hands=[name for name, hand in hands.items() if isinstance(name, str) and callable(hand)
               and name != "codex_restart"],
        restart_hand=callable(hands.get("codex_restart")),
        backend=_backend(backend), versions=plain(dict(versions)) if versions else None,
        directory=str(directory), thread=plain(thread), thread_given=thread is not None,
        may_spend=bool(may_spend), timing=timing,
        replaced=__import__(__spec__.parent + ".proxy4b3_helpers", fromlist=["x"]).replaced(),
        product_version=config.version(), windows_build=windows)
    return dict(found)
