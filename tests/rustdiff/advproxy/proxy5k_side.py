"""Seat proxy5k: the side channel of the advanced proxy - questions car-adv asks from a thread of its own, answered by a
thread of the test's own (examples/advserve/ops_proxy5k.rs).

The pipe (pipe.py) is one request at a time, read by the thread that holds its lock. fleet_view's pass runs where the
test's spawn hands it: on a thread of its own (`fleet._thread`), whose blocked `os.scandir` holds that thread and never
the watcher's tick, and the Dashboard's save looks at the folder on a thread of its own (`bounded`'s
`car-fleet-access`). On Rust that work runs on a thread of advserve's, and its questions come here through two named
pipes of this process (`\\\\.\\pipe\\...`, local IPC, no network): each one is handed to the test's thread that serves
that job (`serve`), which answers it itself - so a test's stand-in that blocks blocks that thread, as on the reference.
Made once per advserve, from the thread that holds the pipe (the seams that need it run inside a request).
"""
from __future__ import annotations

import json
import os
import queue
import secrets
import threading

from .pipe import PIPE, _floats_out

# CreateNamedPipe: inbound / outbound, the first instance only, byte mode, one instance.
_INBOUND, _OUTBOUND, _FIRST = 0x1, 0x2, 0x00080000
_ERROR_PIPE_CONNECTED = 535


class _Side:
    def __init__(self):
        self.lock = threading.Lock()
        self.process = None
        self.writer = None
        self.jobs = {}

    def ensure(self, session):
        """The two pipes, made and handed to advserve (`side.open` on `session`), once per advserve process. Called on
        the thread that holds the pipe, inside a request."""
        if self.process is not None and self.process is PIPE.process:
            return
        import _winapi
        import msvcrt
        token = "%d-%s" % (os.getpid(), secrets.token_hex(8))
        names = (r"\\.\pipe\car-advproxy-%s-questions" % token, r"\\.\pipe\car-advproxy-%s-answers" % token)
        made = [_winapi.CreateNamedPipe(name, access | _FIRST, 0, 1, 1 << 16, 1 << 16, 0, _winapi.NULL)
                for name, access in zip(names, (_INBOUND, _OUTBOUND))]
        PIPE.request(session, "p5k", method="side.open", questions=names[0], answers=names[1])
        for handle in made:
            try:
                _winapi.ConnectNamedPipe(handle, False)
            except OSError as error:
                if getattr(error, "winerror", None) != _ERROR_PIPE_CONNECTED:
                    raise
        reader = open(msvcrt.open_osfhandle(made[0], os.O_RDONLY), "rb")
        self.writer = open(msvcrt.open_osfhandle(made[1], os.O_WRONLY), "wb", buffering=0)
        self.process = PIPE.process
        threading.Thread(target=self._read, args=(reader,), daemon=True, name="advproxy-side").start()

    def _read(self, reader):
        for line in reader:
            try:
                found = json.loads(line)
            except ValueError:
                continue
            with self.lock:
                held = self.jobs.get(found.get("job"))
            if held is not None:
                held.put(found)

    def _write(self, value):
        data = (json.dumps(_floats_out(value), ensure_ascii=True) + "\n").encode("utf-8")
        with self.lock:
            self.writer.write(data)

    def register(self, job):
        held = queue.Queue()
        with self.lock:
            self.jobs[job] = held
        return held

    def serve(self, job, answer, start=None, held=None):
        """Answer `job`'s questions on this thread until it ends (`answer(line)` the seam's answer); `start` begins it
        once this thread is ready for them."""
        held = held if held is not None else self.register(job)
        try:
            if start is not None:
                start()
            while True:
                line = held.get()
                if line.get("ended"):
                    return
                try:
                    said = {"n": line["n"], "answer": answer(line)}
                except BaseException as error:     # noqa: BLE001 - said by class, as every answer
                    said = {"n": line["n"], "raise": type(error).__name__}
                self._write(said)
        finally:
            with self.lock:
                self.jobs.pop(job, None)


SIDE = _Side()
