"""CODEX_AR_CORE=rust: the P12 workers of car-engine's pool, on the Python side (seat proxy5h2; car-harness `workers.rs`).

The reference's `LaunchPool._work` runs on a Python thread of its own beside the tick thread: the engine's
`open_store()`, then `backend.send(thread, words, launch_guard=store.submission_guard(key))`, then `store.close()`.
car-engine's worker is a Rust thread; what it asks of the test's objects comes as lines `{"worker": n, "session": s,
"ask": name, "args": [...]}` while the tick's call is waited for (engineproxy `_Engine._pump`), and each worker's asks
are answered HERE, in order, on a Python thread of that worker's own - so its store is opened, used and closed on one
thread, and its send waits beside the tick thread's claims as the reference's does (SQLite's lock between them, never
the pipe). The answer goes back as `{"worker_answer": n, "value": v}` / `{"raise": class}` / `{"panic": ...}`.

Not a test module, and stdlib only at import.
"""
from __future__ import annotations

import queue
import threading


class Worker:
    """One worker of car-engine's pool: what it asks, answered in order on its own thread."""

    def __init__(self, proxy, pipe, number, engine):
        self.proxy, self.pipe, self.number, self.engine = proxy, pipe, number, engine
        self.store, self.held, self.asks = None, [], queue.Queue()
        self.thread = threading.Thread(target=self._run, name="car-harness worker %s" % number, daemon=True)
        pipe.__dict__.setdefault("made_workers", []).append(self)
        self.thread.start()

    def put(self, name, args):
        self.asks.put((name, args))

    def _run(self):
        engineproxy = self.proxy
        while True:
            asked = self.asks.get()
            if asked is None:          # `finish`: car-engine answered the call, so this worker asks nothing more
                return
            name, args = asked
            try:
                found = {"value": engineproxy.plain(self._asked(name, args))}
            except engineproxy.Panic as exc:
                found = {"panic": str(exc)}
            except Exception as exc:          # car-engine's worker takes it as the reference's `_work` does
                found = {"raise": type(exc).__name__}
            done = name == "worker.close" or (name == "worker.open_store" and "value" not in found)
            if done:
                self.pipe.workers.pop(self.number, None)
            self.pipe.write(dict(found, worker_answer=self.number))
            if done:
                return

    def _asked(self, name, args):
        engine = self.engine
        if engine is None:
            raise RuntimeError("car-harness: the worker's engine is gone")
        if name == "worker.open_store":
            # `store = self._open_store()`: the engine's `open_store` as the test set it, called on this thread
            self.store = engine.open_store()
            return None
        if name == "worker.send":
            # `call(thread, words, launch_guard=store.submission_guard(key))`: core's own backend's send
            thread, prompt, key = args
            guard = self.store.submission_guard(key) if key is not None else None
            return engine.backend.send(thread, prompt, launch_guard=guard)
        if name == "worker.guard_enter":
            # a channel's send (plugrecords.guarded_send): the worker store's launch guard entered, held until exit
            held = self.store.submission_guard(args[0])
            permitted = held.__enter__()
            self.held.append(held)
            return bool(permitted)
        if name == "worker.guard_exit":
            return self.held.pop().__exit__(None, None, None)
        if name == "worker.close":
            return self.store.close()
        return engine._asked(name, args)


def route(proxy, pipe, message):
    """A worker's ask, read by the thread that pumps the pipe (`proxy`: engineproxy, as loaded): handed to that
    worker's thread, made at its first ask."""
    number = message.get("worker")
    found = pipe.workers.get(number)
    if found is None:
        found = pipe.workers[number] = Worker(proxy, pipe, number, pipe.engines.get(message.get("session")))
    found.put(message.get("ask"), message.get("args") or [])


def finish(pipe, engine):
    """Every worker of `engine` ended and joined once car-engine answered its call (seat coreharness's rule, kept at
    Integration 16): car-engine's pool joined every worker before the tick returned, so none asks again, and no Python
    thread of a worker outlives the tick, as none of the reference's pool does (test_launch_pool's "no worker outlives
    the tick"). A worker that already ended (its store closed, or one that could not be opened) is only joined."""
    made = pipe.__dict__.get("made_workers") or []
    for worker in [each for each in made if each.engine is engine]:
        made.remove(worker)
        if pipe.workers.get(worker.number) is worker:
            pipe.workers.pop(worker.number, None)
        worker.asks.put(None)
        worker.thread.join(10)
