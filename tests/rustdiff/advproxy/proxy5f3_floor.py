"""Seat proxy5f3: the pipe's floor - which thread may write to advserve and read from it now (pipe.py).

advserve answers one line at a time and handles a request that comes while it waits for an answer as nested inside
that wait (wire.rs): its calls form a stack, innermost last. The pipe used to hold one lock for a whole request, so a
second thread of the test waited until the first thread's request was over. The reference has no pipe: two threads
of a test call the product at once (test_advanced_steer_send's two bridge requests, which a barrier holds inside the
test's patched `latest_status` until both are there). The floor keeps advserve's stack and lets them:

* a request may start when no request is going, from the thread whose request is innermost (a nested call made from
  inside its own answer - the lock's re-entry, as before), or while the innermost request's thread is answering a
  world ask - a function of the test's own, which may wait on another thread - and then it is nested there;
* only the innermost request's thread reads and writes; one that answered a world ask waits until its request is the
  innermost again before it writes its answer, so every line reaches advserve in the order of its stack.

Every other ask (a scoped call, a hook, a view, an edge) is answered on the floor as before: nothing interleaves there.
"""
from __future__ import annotations

import contextlib
import threading


class _Frame:
    """One request going: its thread, and whether that thread is answering a world ask now."""
    __slots__ = ("thread", "answering")

    def __init__(self, thread):
        self.thread, self.answering = thread, False


class Floor:
    def __init__(self):
        self.held = threading.Condition()
        self.stack = []                              # the requests going, innermost last

    def _may_start(self, me) -> bool:
        if not self.stack:
            return True
        top = self.stack[-1]
        return top.thread == me or top.answering

    @contextlib.contextmanager
    def request(self):
        """One request of this thread: started when the floor allows it, the innermost until its reply is read."""
        me = threading.get_ident()
        with self.held:
            while not self._may_start(me):
                self.held.wait()
            frame = _Frame(me)
            self.stack.append(frame)
        try:
            yield
        finally:
            with self.held:
                self.stack[:] = [each for each in self.stack if each is not frame]
                self.held.notify_all()

    @contextlib.contextmanager
    def answering(self, world: bool):
        """The innermost request's thread answering an ask: a world ask leaves the floor open meanwhile, and its answer
        waits until this request is the innermost again."""
        if not world or not self.stack:
            yield
            return
        with self.held:
            frame = self.stack[-1]
            frame.answering = True
            self.held.notify_all()
        try:
            yield
        finally:
            with self.held:
                frame.answering = False
                while self.stack and self.stack[-1] is not frame:
                    self.held.wait()
