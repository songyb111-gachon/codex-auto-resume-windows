"""CODEX_AR_CORE=rust for the core's own modules (seat coreproxy-store, TESTS-RUST-DESIGN sections 3.2, 5 Stage 2, 8 rows
3a-3d; maintainer 2026-12-06 "테스트도 러스트 위주로", T3/T4): the Python-only tests reach the Rust core UNEDITED. As a module
table.py names loads, each name its row forwards is replaced by this package's forwarder, which answers through one
`car-harness serve` (src/rust/crates/car-harness/src/lib.rs `coreproxy`) - the advanced proxy's way (advproxy/), for core.

`tests/rustdiff/shim.py` hands every module of `table.MODULES` this package's `patch` as it loads (ONE hook there).
Loaded by path (`rustdiff_coreproxy`), stdlib only at import: the product's modules are imported where used.
OPT-IN: only CODEX_AR_COREPROXY=1 (ledger.py's Rust lanes set it) forwards; unset or anything else leaves every core
module the reference's under CODEX_AR_CORE=rust - the rust-core and rust-proxy lanes as before the proxy (dev 192e56166),
and reach's before.

    __init__.py  the pipe (Pipe.request: reach.py's route `core`), the questions the Rust side asks back, `patch`
    table.py     THE place: every forwarded module, its seat, its names, and what of it is not (yet) forwarded
    store.py     seat 3a: `codex_auto_resume.store.Store` as a session of car-store (car-harness coreproxy_store.rs)
    ledger.py    every proxied file proved both ways, test by test (`--run`), and the mutation kills (`--faults`)
    CORE-LEDGER  the rows only grow: a file and the test ids held on Rust, with the forward that made them

How a later seat adds its area (3b codex/classify, 3c settings/control, 3d platform/surface/watcher):
1. Serve it: `car-harness/src/coreproxy_<area>.rs` with `answer(op, request)`, and one arm in car-harness/src/lib.rs
   `coreproxy` (`Some(("<area>", op)) => coreproxy_<area>::answer(op, request)`), and the fault switch
   (`coreproxy_store::FAULT`: the named method's answer changed).
2. Forward it: `coreproxy/<area>.py`, each forwarder calling `PIPE.request("coreproxy.<area>.<op>", ...)`; a forward
   never falls back to the reference (a hollow forward): a refusal of the Rust side is raised, as the reference's class.
3. Name it: a row in table.py's MODULES (`forwards={"Name": "<area>.Name"}`).
4. Prove it: `python -X utf8 tests/rustdiff/coreproxy/ledger.py --run <files>` then `--faults <files>`, and the rows
   into CORE-LEDGER (tests/test_core_ledger.py checks each against the tree).
"""
from __future__ import annotations

import atexit
import importlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import threading
import time

PACKAGE = __name__
VARIABLE = "CODEX_AR_COREPROXY"
COUNT = "CODEX_AR_COREPROXY_COUNT"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
# The harness's own process start, taken as this package loads: a test's patch of subprocess.Popen is the product's.
_POPEN = subprocess.Popen
ROOT = Path(__file__).resolve().parents[3]
# Every real-world guard of car-platform (brief SAFETY): set on the harness, never unset. The registry's is a private
# folder of this process (the store reaches no registry; the guard is there all the same).
GUARDS = {"CAR_NO_REAL_ENGINE": "1", "CAR_NO_REAL_POWER": "1", "CAR_NO_REAL_LAUNCH": "1", "CAR_NO_REAL_PROCESSES": "1",
          "CAR_NO_REAL_SECRETS": "1", "CAR_NO_REAL_NETWORK": "1", "CAR_NO_REAL_TOAST": "1", "CAR_NO_REAL_IPC": "1"}


def wanted() -> bool:
    return os.environ.get(VARIABLE, "1") != "0"


def _lane_popen():
    """The shim's own Popen (seat corefix), else this package's."""
    taken = getattr(sys.modules.get("rustdiff_shim"), "lane_popen", None)
    return (taken() if callable(taken) else None) or _POPEN


def harness() -> Path:
    named = os.environ.get("CODEX_AR_HARNESS_EXE")
    if named:
        return Path(named)
    target = Path(os.environ["CARGO_TARGET_DIR"]) if os.environ.get("CARGO_TARGET_DIR") else ROOT / "src" / "rust" / "target"
    return target / "release" / "car-harness.exe"


class Refused(RuntimeError):
    """The pipe itself failed (the harness ended, or answered something that is no reply): never the reference's answer."""


# The store's SQLite busy timeout (`sqlite3.connect(..., timeout=10)`, car-store session.rs BUSY_TIMEOUT).
BUSY_SECONDS = 10.0


class Pipe:
    """One `car-harness serve` for this process's core proxy, started at the first request. One lock, re-entered by the
    thread that holds it; while a request waits, the Rust side's questions (`{"ask": name, "args": [...]}`) are answered
    by ASKS[name] and written back, before its reply `{"id", "reply"}` ends the wait.

    A store guard held across its body (store.py `_Guard`) holds car-store's write transaction in the one car-harness: a
    store request of another thread then waits here (`hold`) until the guard is let go, as it would wait for SQLite's
    lock in the reference - sent, it would wait inside car-harness, where the guard's own exit could not reach it. It
    waits no longer than SQLite would (BUSY_SECONDS): a read the reference lets through must not wait for ever on a body
    that waits for it."""

    def __init__(self):
        self.lock, self.process, self.next_id, self.counts = threading.RLock(), None, 0, {}
        self.asks = {}
        self.free = threading.Condition(self.lock)
        self.holder, self.held = None, 0
        # the CAR_NO_REAL_REGISTRY folder of each harness this process started: removed with it (`end`, at exit)
        self.registries = []

    def hold(self) -> None:
        """A store guard entered on this thread (under `lock`)."""
        with self.lock:
            self.holder, self.held = threading.get_ident(), self.held + 1

    def let_go(self) -> None:
        with self.lock:
            self.held -= 1
            if self.held <= 0:
                self.holder, self.held = None, 0
                self.free.notify_all()

    def start(self):
        if self.process is None or self.process.poll() is not None:
            self._remove_registries()             # an earlier harness of this process ended: its folder goes with it
            environment = dict(os.environ, **GUARDS)
            self.registries.append(tempfile.mkdtemp(prefix="car-coreproxy-registry-"))
            environment["CAR_NO_REAL_REGISTRY"] = self.registries[-1]
            self.process = _lane_popen()([str(harness()), "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                         stderr=subprocess.DEVNULL, creationflags=NO_WINDOW, cwd=str(ROOT),
                                         env=environment)
        return self.process

    def _write(self, message) -> None:
        process = self.start()
        process.stdin.write((json.dumps(message, ensure_ascii=True) + "\n").encode("utf-8"))
        process.stdin.flush()

    def request(self, call, **fields):
        """The reply's value for `call`; Refused where the pipe broke."""
        with self.lock:
            if call.startswith("coreproxy.store."):
                # at most SQLite's own busy time: then it is sent, and waits in car-harness as SQLite would
                deadline = time.monotonic() + BUSY_SECONDS
                while self.holder is not None and self.holder != threading.get_ident():
                    left = deadline - time.monotonic()
                    if left <= 0:
                        break
                    self.free.wait(left)
            counted = "%s %s" % (call, fields["method"]) if "method" in fields else call
            self.counts[counted] = self.counts.get(counted, 0) + 1
            self.next_id += 1
            wanted_id = self.next_id
            self._write(dict(fields, id=wanted_id, call=call))
            while True:
                line = self.process.stdout.readline()
                if not line:
                    raise Refused("car-harness ended (exit %s)" % self.process.poll())
                message = json.loads(line)
                if "ask" in message:
                    self._write(self._answer(message))
                    continue
                if message.get("id") != wanted_id:
                    raise Refused("car-harness answered %r to request %d" % (message.get("id"), wanted_id))
                reply = message.get("reply") or {}
                if not reply.get("ok"):
                    raise Refused("car-harness refused %s: %s" % (call, reply.get("error")))
                return reply.get("value")

    def _answer(self, message) -> dict:
        asked = self.asks.get(message.get("ask"))
        try:
            if asked is None:
                raise LookupError("no answer for %r" % message.get("ask"))
            return {"value": asked(*message.get("args", []))}
        except Exception as exc:              # the question's own raise, handed over by its class
            return {"raise": type(exc).__name__}

    def _remove_registries(self) -> None:
        while self.registries:
            shutil.rmtree(self.registries.pop(), ignore_errors=True)

    def end(self) -> None:
        """At this process's exit: the harness it started is let go (its stdin closed: `serve` ends at end of input;
        killed only where it has not ended in 10 s - this process's own child), then its registry folder removed, so a
        proxied test process leaves no car-coreproxy-registry-* in TEMP."""
        process = self.process
        if process is not None:
            try:
                if process.poll() is None:
                    process.stdin.close()
                    process.wait(timeout=10)
            except (OSError, ValueError, subprocess.TimeoutExpired):
                process.kill()
                process.wait()
        self._remove_registries()

    def write_counts(self) -> None:
        named = os.environ.get(COUNT)
        if named and self.counts:
            with open(named, "a", encoding="utf-8") as out:
                out.write(json.dumps({"counts": self.counts}, sort_keys=True) + "\n")


PIPE = Pipe()
atexit.register(PIPE.write_counts)
atexit.register(PIPE.end)


def modules() -> tuple:
    """The dotted names of the modules this package forwards names of (shim.py's finder asks)."""
    from . import table
    return tuple(table.MODULES)


def patch(module) -> None:
    """Replace the forwarded names of `module` (table.py), once."""
    from . import table
    row = table.MODULES.get(module.__name__)
    if row is None or not row.forwards or getattr(module, "__coreproxy__", False):
        return
    for name, target in row.forwards.items():
        where, _, attribute = target.rpartition(".")
        found = getattr(importlib.import_module(PACKAGE + "." + where), attribute)
        reference = getattr(module, name, None)
        installer = getattr(found, "__coreproxy_install__", None)
        setattr(module, name, installer(reference) if installer else found)
    module.__coreproxy__ = True
