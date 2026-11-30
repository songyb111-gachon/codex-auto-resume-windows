"""A second pipe for one call of seat proxy5e (advserve `ops_proxy5e_side.rs`): the asks car-adv makes on a thread of
its own while the test's thread waits on the main pipe for the call's reply - the Stop hook's worker (hook.handler.main:
its hands read beside the budget the main thread waits out), the report's jobs (report.flow: gh asked while the
Dashboard's bridge goes on).

The main pipe is one line each way, read by the test's thread that made the call: an ask written there by another
thread of advserve's would be answered on that thread, inside its wait, so a hand that holds (MainTests' `latest`, 30 s)
would hold the call's reply behind it. Here each ask is a JSON line on a named pipe of this call's own, answered on a
thread of this process's own, so the reply and a held hand cross as the reference's threads do. The answers are the
test's own callables (no call back into advserve is made from them). The pipe is this process's: its name is made here,
the first instance, local clients only; advserve opens it by name and closes it when its threads let it go.
"""
from __future__ import annotations

import itertools
import json
import os
import threading

from .pipe import plain, raised_answer

_COUNT = itertools.count(1)
_FIRST_INSTANCE = 0x00080000          # FILE_FLAG_FIRST_PIPE_INSTANCE
_REJECT_REMOTE = 0x00000008           # PIPE_REJECT_REMOTE_CLIENTS
_CONNECTED = 535                      # ERROR_PIPE_CONNECTED


class Side:
    def __init__(self, answers: dict):
        import _winapi
        self.answers = answers
        self.kept = None
        self.connected = threading.Event()
        self.name = r"\\.\pipe\car-advproxy-p5e-%d-%d" % (os.getpid(), next(_COUNT))
        self.handle = _winapi.CreateNamedPipe(self.name, _winapi.PIPE_ACCESS_DUPLEX | _FIRST_INSTANCE,
                                              _REJECT_REMOTE, 1, 65536, 65536, 0, _winapi.NULL)
        self.thread = threading.Thread(target=self._serve, name="advproxy-side", daemon=True)
        self.thread.start()

    def _serve(self):
        import _winapi
        import msvcrt
        try:
            _winapi.ConnectNamedPipe(self.handle, False)
        except OSError as error:
            if getattr(error, "winerror", None) != _CONNECTED:
                _winapi.CloseHandle(self.handle)
                return
        self.connected.set()
        stream = open(msvcrt.open_osfhandle(self.handle, 0), "r+b", buffering=0)
        with stream:
            while True:
                try:
                    line = stream.readline()
                except OSError:
                    return
                if not line:
                    return
                asked = json.loads(line)
                try:
                    reply = {"answer": plain(self.answers[asked["name"]](asked))}
                except BaseException as error:     # noqa: BLE001 - the hand's raise, said by class and kept whole
                    if self.kept is None:
                        self.kept = error
                    reply = raised_answer(error)
                try:
                    stream.write((json.dumps(reply, ensure_ascii=True) + "\n").encode("ascii"))
                except OSError:
                    return

    def done(self):
        """After the call: a pipe advserve never opened is opened here and let go, so its thread ends."""
        if not self.connected.is_set():
            try:
                with open(self.name, "r+b", buffering=0):
                    pass
            except OSError:
                pass
