"""The pump of seat proxy5b4: the asks car-adv's own threads make, answered while the test does something else.

car-adv's loopback server answers each request on a thread of its own (`local-api-request`) and the resident's Telegram
poll runs on another (`telegram`): what they ask of the test (its layer, Secrets, clock, its poller's life) waits in
advserve until advserve's main thread asks it (examples/advserve/wire.rs `beside`, `serve_workers`) - as each request
of the test begins and ends. While the test waits for a server's answer with http.client, or for its own poller with
an Event, it makes no request: this pump makes them, `p5b4` `beside.serve`, a fiftieth of a second each, on a thread of
this process, for as long as one of them holds it (`hold`/`release`). The answers run on that thread, as the reference's
own server and poller call the test's objects from threads of theirs.
"""
from __future__ import annotations

import threading
import time

from .pipe import PIPE, Exited

_LOCK = threading.Lock()
_HELD = [0]
_THREAD = [None]
WAIT = 0.02


def hold() -> None:
    """One more user of the pump: it runs (started here if it was not) until every user has let it go."""
    with _LOCK:
        _HELD[0] += 1
        if _THREAD[0] is None:
            made = threading.Thread(target=_run, name="advproxy-beside", daemon=True)
            _THREAD[0] = made
            made.start()


def release() -> None:
    with _LOCK:
        _HELD[0] = max(0, _HELD[0] - 1)


def _run() -> None:
    while True:
        with _LOCK:
            if _HELD[0] == 0:
                _THREAD[0] = None
                return
        try:
            PIPE.request(0, "p5b4", method="beside.serve", wait=WAIT)
        except Exited:
            with _LOCK:
                _THREAD[0] = None
            return
        except Exception:      # noqa: BLE001 - a pump that failed once asks again; the asks it serves say their own
            pass
        time.sleep(0.001)      # the test's own thread takes the pipe's lock between two of these


class Held:
    """A hold let go once, by `close` or when its owner is collected."""

    def __init__(self):
        self.held = True
        hold()

    def close(self) -> None:
        if self.held:
            self.held = False
            release()
