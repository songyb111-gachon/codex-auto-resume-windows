"""The forwarders of seat proxy5b2: control/remote.py's cards (api_view, api_token_new, pair_state, pair_start), car-adv's
`control::remote` over its runtime through advserve's `p5b3` call (examples/advserve/ops_proxy5b3.rs `card_call`).

The test's Secrets object is car-adv's backend (proxy5b's asked Secrets: each target asked back here as (capability,
name)); a call handed none meets the test's patch of `keep.secrets_of`, else an empty one of this process's own - never
this PC's Credential Manager. The cards' seams are asked here: `running` (the test's `running=`, else its patch of the
module's `_running`, else car-adv's mutex probe of the test's home), `watcher` (its `watcher=`, else the reference's
`_watcher`: core's control layer for the test's paths), `addresses` (its `addresses=`, else the resident's record, read by
car-adv), the new token (`random.token_urlsafe(32)` of the module, as the test patched it), the pairing code and the
courier's start (proxy5b's: the test's `start=`, else its patch of courier.launch.start, else nothing started).

    control.remote    api_view, api_token_new, pair_state, pair_start      (car_adv::control::remote)
"""
from __future__ import annotations

from .pipe import PIPE, plain
from .proxy5b_courier import _Asker, _module, _reference, _rust, _secrets_of


class _CardAsker(_Asker):
    def __init__(self, runtime, secrets, *, running=None, watcher=None, addresses=None, start=None):
        super().__init__(secrets, runtime, start=start)
        self.running, self.watcher, self.addresses = running, watcher, addresses

    def answer(self, line):
        from . import worlds
        name = line["name"]
        module = _module("control.remote")
        if name == "running":
            found = self.running or worlds._patched(module, "_running")
            return {"default": True} if found is None else {"value": bool(found(self.runtime))}
        if name == "watcher":
            return bool((self.watcher or module._watcher)(self.runtime))
        if name == "addresses":
            return plain(list(self.addresses()))
        if name == "token":
            return module.random.token_urlsafe(32)
        return super().answer(line)


def _card(method, runtime, asker, *arguments, **fields):
    number = PIPE.session(asker)
    return PIPE.request(runtime._session, "p5b3", method=method, asker=number,
                        args=[plain(each) for each in arguments], **fields)


def api_view(runtime, *, copy=False, host=None, copy_token=False, secrets=None, running=None, watcher=None,
             addresses=None) -> dict:
    if not _rust(runtime):
        return _reference("control.remote", "api_view")(runtime, copy=copy, host=host, copy_token=copy_token,
                                                         secrets=secrets, running=running, watcher=watcher,
                                                         addresses=addresses)
    asker = _CardAsker(runtime, _secrets_of(runtime, secrets), running=running, watcher=watcher, addresses=addresses)
    return _card("card.api_view", runtime, asker, copy, host, copy_token, addresses=addresses is not None)


def api_token_new(runtime, *, secrets=None, running=None, watcher=None) -> dict:
    if not _rust(runtime):
        return _reference("control.remote", "api_token_new")(runtime, secrets=secrets, running=running,
                                                              watcher=watcher)
    asker = _CardAsker(runtime, _secrets_of(runtime, secrets), running=running, watcher=watcher)
    return _card("card.api_token_new", runtime, asker)


def pair_state(runtime, *, secrets=None, running=None, watcher=None) -> dict:
    if not _rust(runtime):
        return _reference("control.remote", "pair_state")(runtime, secrets=secrets, running=running, watcher=watcher)
    asker = _CardAsker(runtime, _secrets_of(runtime, secrets), running=running, watcher=watcher)
    return _card("card.pair_state", runtime, asker)


def pair_start(runtime, *, secrets=None, start=None) -> dict:
    if not _rust(runtime):
        return _reference("control.remote", "pair_start")(runtime, secrets=secrets, start=start)
    asker = _CardAsker(runtime, _secrets_of(runtime, secrets), start=start)
    return _card("card.pair_start", runtime, asker)


# ------------------------------------------------------------------ the layer's rules (car-adv's `Layer` asked back)

class _LayerAsker:
    """Core's control layer as car-adv's rules ask it: the module's `pending_rows(layer)` and `status_document(layer,
    now)` as the test patched them, and the layer's own methods."""

    def __init__(self, layer):
        self.layer = layer

    def answer(self, line):
        name, args = line["name"], line.get("args") or []
        module = _module("control.remote")
        layer = self.layer
        if name == "layer.pending_rows":
            return plain(list(module.pending_rows(layer)))
        if name == "layer.status_document":
            return plain(module.status_document(layer, *args))
        if name == "layer.set_enabled":
            return plain(layer.set_enabled(*args))
        if name == "layer.cancel_interruption":
            return plain(layer.cancel_interruption(args[0], actor=args[1]))
        if name == "layer.release_hold":
            return plain(layer.release_hold(args[0], args[1], actor=args[2]))
        if name == "layer.watcher_running":
            found = layer.watcher_running()
            return found if isinstance(found, bool) else None
        raise RuntimeError("no such question: %s" % name)

    def raised(self, reply):
        name = reply.get("raised")
        if name == "Stale":
            return _module("control.remote").Stale()
        return _Asker.raised(self, reply)


def _rule(method, layer, *arguments):
    asker = _LayerAsker(layer)
    number = PIPE.session(asker)
    return PIPE.request(number, "p5b3", method=method, args=[plain(each) for each in arguments])


def pending(layer) -> dict:
    return _rule("layer.pending", layer)


def snapshot(rows) -> str:
    return _rule("layer.snapshot", None, list(rows))


def listing(rows) -> list:
    return _rule("layer.listing", None, list(rows))


def metrics(document) -> str:
    return _rule("layer.metrics", None, document)


def resolve(layer, alias, listed) -> dict:
    return _rule("layer.resolve", layer, alias, listed)


def pause(layer) -> dict:
    return _rule("layer.pause", layer)


def cancel(layer, alias, listed) -> dict:
    return _rule("layer.cancel", layer, alias, listed)


def release(layer, alias, listed) -> dict:
    return _rule("layer.release", layer, alias, listed)


def lift_pause(layer) -> dict:
    return _rule("layer.lift_pause", layer)
