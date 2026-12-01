"""Seat proxy5a3: the chat's channel and the prompt queue's picture channel - car-adv's (advserve `p5a3`,
ops_proxy5a3.rs).

Both reference classes subclass engine.markerfree's MarkerFreeContinuation, which is car-adv's forwarder
(proxy5a2_goal.py); here they are forwarded too:

* `chat.Channel(paths, session=)` and `promptqueue.ImageChannel(paths, images, session=)`: a test's own is car-adv's -
  its hooks car-adv's marker-free code's (the forwarder's base), its `send` car-adv's (`markerfree::send_in` with the
  chat's words or the queue's pictures), its session asked of this object as the runtime's code's is (`_session`: its
  `_open`, else the reference's default over the guarded `inuse.backend`), a launch guard it is handed entered over the
  pipe.
* A channel car-adv's chat or prompt queue code names at P5 comes back marked with its capability (advserve hooked.rs,
  `{"rust": n, "kind": "channel", "capability"}`): the test meets it as an instance of these classes, whose `send` -
  patched or not (`patch.object(promptqueue.ImageChannel, "send", spied)`) - sends through car-adv's channel. The
  chat's is the runtime's code's own `channel` (`self.assertIs(..., code.channel)`).
* The runtime's codex_chat code has a `channel` (worlds.py `RustCode.MADE`): what the test sets on it
  (`code.channel._open = ...`) is the session car-adv's chat channel opens (the `session` seam, worlds.rs `open_of`).
* prompt_queue's `sender(record, backend)`, `delivery(record)` and `watched_due(view)` called on the runtime's code are
  car-adv's (advserve `code_call`, ops_proxy5a3.rs `code_call`), and usage_pause's `_remember(thread, turn, window)`.
* A shipped code's own `Scoped` a test reaches on the code (`pause._scoped.continuations.end(...)`, `CodeScoped`):
  car-adv's on the runtime's scope of that capability, a handle's method by its dotted name (advserve `code_scoped`).
"""
from __future__ import annotations

import contextlib

from .pipe import PIPE, plain
from .proxy5a2_goal import _LIVE, MarkerFreeContinuation

CHAT, QUEUE = "codex_chat", "prompt_queue"


def _worlds():
    from . import worlds
    return worlds


def _guarded(paths, capability):
    """`Session(inuse.backend(paths), capability=...)` as the reference's `_session()` falls back to it - that backend
    guarded (worlds.py `_default_backend`: never an engine or a Codex home outside the run)."""
    from types import SimpleNamespace
    from codex_auto_resume_advanced.codex import inuse, protocol
    return protocol.Session(_worlds()._default_backend(SimpleNamespace(inuse=inuse), paths), capability=capability)


class _ChannelOf:
    """What the chat's and the picture channel's forwarders share: car-adv's send over the session asked of this
    object, or of car-adv's channel the runtime's code named (`_thing`)."""

    CAPABILITY = ""
    _thing = None
    _open = None

    @classmethod
    def _bare(cls, paths, thing=None):
        """One made without a car-adv code of its own: the runtime's code's channel, or one car-adv named at P5."""
        made = object.__new__(cls)
        made.paths, made._open, made._scoped = paths, None, None
        if thing is not None:
            made._thing = thing
        return made

    def _own_number(self):
        if not self.__dict__.get("_number"):
            self._number = PIPE.session(self)
            _LIVE.append(self)
        return self._number

    def _images(self):
        return None

    def _session(self):
        if self._open is not None:
            return self._open()
        return _guarded(self.paths, self.CAPABILITY)

    def send(self, thread_id, prompt, *, launch_guard=None, client_id=None):
        thing = self.__dict__.get("_thing")
        if thing is not None and (launch_guard is None or isinstance(launch_guard, contextlib.nullcontext)):
            # car-adv's channel the code named: core hands it no guard (car-policy's Channel::send takes none) - or,
            # through core's engine proxy since seat corefix, the guard core already entered and let go
            # (`nullcontext(True)`, Integration 15 part 2)
            return thing.send(thread_id, prompt, client_id)
        self._guard = launch_guard
        try:
            return PIPE.request(self._own_number(), "p5a3", method="channel.send", capability=self.CAPABILITY,
                                images=self._images(), thread_id=plain(thread_id), prompt=plain(prompt),
                                client_id=plain(client_id), guard=launch_guard is not None)
        finally:
            self._guard = None

    def pools(self):
        from codex_auto_resume_advanced.vocabulary import ArmingWarning
        thing = self.__dict__.get("_thing")
        found = thing._ask("pools") if thing is not None else PIPE.request(0, "p5a3", method="channel.pools")
        return ArmingWarning(found) if isinstance(found, str) else found


class Channel(_ChannelOf, MarkerFreeContinuation):
    """car-adv's chat channel (engine.chat.Channel)."""

    CAPABILITY = CHAT

    def __init__(self, paths, *, session=None):
        MarkerFreeContinuation.__init__(self, paths, session=session)
        self._scoped = None


class ImageChannel(_ChannelOf, MarkerFreeContinuation):
    """car-adv's picture channel (engine.promptqueue.ImageChannel)."""

    CAPABILITY = QUEUE

    def __init__(self, paths, images, *, session=None):
        MarkerFreeContinuation.__init__(self, paths, session=session)
        self._scoped = None
        self.images = tuple(images)

    def _images(self):
        return [str(each) for each in (self.__dict__.get("images") or ())]


# ------------------------------------------------------------------ the runtime's codes (worlds.py, runtime.py)

def _code_channel(code):
    """The runtime's codex_chat code's `channel`, made once."""
    made = code.__dict__.get("channel")
    if made is None:
        made = Channel._bare(code._runtime.paths)
        object.__setattr__(code, "channel", made)
    return made


def _sender(code):
    def sender(record, backend=None):
        return code._runtime._said(code._runtime._call("code_call", code.capability, "sender", [plain(record)]))
    return sender


def _watched_due(code):
    def watched_due(view):
        runtime = code._runtime
        found = runtime._call("code_call", code.capability, "watched_due", [], view=runtime._view_id(view))
        return runtime._said(found)
    return watched_due


class _Handle:
    """One handle of a code's own `Scoped` (`scoped.continuations`): each method car-adv's, by its dotted name."""

    def __init__(self, scoped, name):
        self._scoped, self._name = scoped, name

    def __getattr__(self, method):
        if method.startswith("_"):
            raise AttributeError(method)
        return self._scoped._method("%s.%s" % (self._name, method))


class CodeScoped:
    """A shipped code's own `Scoped` as a test reaches it on the code (`pause._scoped`): car-adv's, on the runtime's
    scope of that capability (advserve runtime call `code_scoped`, car-adv test seam `runtime::scoped_for`)."""

    HANDLES = ("continuations", "resets", "prompts", "meter", "runs", "chat")

    def __init__(self, runtime, capability):
        self._runtime, self.capability = runtime, capability

    def _method(self, name):
        from .runtime import _shaped

        def call(*arguments, **keywords):
            found = PIPE.request(self._runtime._session, "runtime", method="code_scoped",
                                 args=[plain(each) for each in arguments], kwargs=plain(keywords),
                                 capability=self.capability, name=name)
            return _shaped(name, found)
        return call

    def __getattr__(self, name):
        if name.startswith("_"):
            raise AttributeError(name)
        if name in CodeScoped.HANDLES:
            return _Handle(self, name)
        return self._method(name)


def _code_scoped(code):
    made = code.__dict__.get("_scoped")
    if made is None:
        made = CodeScoped(code._runtime, code.capability)
        object.__setattr__(code, "_scoped", made)
    return made


def _remember(code):
    def remember(thread, turn, window):
        found = code._runtime._call("code_call", code.capability, "_remember",
                                    [plain(thread), {name: plain(getattr(turn, name, None))
                                                     for name in ("ordinal", "status", "turn_id")}, plain(window)])
        return code._runtime._said(found)
    return remember


# Integration 15 part 2: codex_chat's P5 `sender(record, backend)` and P15 `delivery(record)` called on the code
# (test_advanced_chat RecoveryTests) are car-adv's too
MADE = {CHAT: {"channel": _code_channel, "sender": _sender}, QUEUE: {"sender": _sender, "watched_due": _watched_due},
        "usage_pause": {"_remember": _remember, "_scoped": _code_scoped}}
SAID = {QUEUE: ("delivery",), CHAT: ("delivery",)}


def thing(runtime, made, capability):
    """A channel car-adv's code named at P5 (`made`, the runtime's `_RustThing`), as the test meets it."""
    if capability == CHAT:
        code = runtime._code.get(CHAT)
        if code is None:
            runtime._rust_code(runtime.registry.get(CHAT))
            code = runtime._code.get(CHAT)
        channel = _code_channel(code) if code is not None else Channel._bare(runtime.paths)
        channel._thing = made
        return channel
    if capability == QUEUE:
        return ImageChannel._bare(runtime.paths, made)
    return made


def session_seam(base):
    """worlds.py's `session` seam, a chat or picture channel's own session first: the runtime chat code's `channel` (its
    `_open` the test set) or a forwarder of this module (its own world)."""
    def seam(runtime, capability, code, named):
        worlds = _worlds()
        channel = code if isinstance(code, _ChannelOf) else None
        if channel is None and capability == CHAT and code is not None:
            channel = _code_channel(code)
        if channel is None:
            return base(runtime, capability, code, named)
        try:
            return worlds._keep(runtime, channel._session())
        except Exception as error:   # noqa: BLE001 - said as the session's own raise, or re-raised
            return worlds._session_error(error)
    return seam
