"""The forwarders of seat proxy5e for the Stop hook: its format, its handler and its declaration, car-adv's (advserve
`p5e`, examples/advserve/ops_proxy5e_hook.rs), each with the reference's signature.

    hook.format          allowed_keys, declaration, commands_in, answer             (car_adv::hook::format)
    hook.handler         pick, read_input, stop_of, turn_key, decide, main          (car_adv::hook::handler)
    control.hookplugin   launcher, target, write, remove, present, follow,
                         write_declaration, remove_declaration                      (car_adv::control::hookplugin)

A format the test makes (`dataclasses.replace(FORMAT, ...)`) crosses as its fields. `pick` reads the test's document key
by key, only the allowed ones (car-adv's `pick_from`): a document that fails any other read fails car-adv's too. The
handler's hands (`handler.Hands`, the test's subclass) are asked for every read and the claim on a second pipe of the
call's own (proxy5e_side.py), so a hand that holds and the budget's answer cross. The module's limits
(BUDGET_SECONDS, CLAIM_MARGIN_SECONDS, COMMIT_GRACE_SECONDS) are read at each call. The declaration's one write and one
removal are car-adv's own unless the test replaced `hookplugin.WRITER` / `REMOVER`, which are then asked.
"""
from __future__ import annotations

import dataclasses
from pathlib import Path
import sys

from .pipe import PIPE, plain
from .proxy5e_report import _Asker


def _module(name):
    return sys.modules["codex_auto_resume_advanced." + name]


def _reference(module, name):
    found = getattr(_module(module), name)
    return getattr(found, "__advproxy_reference__", None) or found


def _format(found):
    if found is None:
        found = _module("hook.format").FORMAT
    return {field.name: plain(getattr(found, field.name)) for field in dataclasses.fields(found)}


class _HookAsker(_Asker):
    def __init__(self, side=None, **answers):
        super().__init__(**answers)
        self.side = side
        self.kept = None

    def raised(self, reply):
        name = reply.get("raised")
        for kept in (self.kept, getattr(self.side, "kept", None)):
            if kept is not None and type(kept).__name__ == name:
                return kept
        return super().raised(reply)


def _call(method, *arguments, side=None, **answers):
    asker = _HookAsker(side, **answers)
    number = PIPE.session(asker)
    try:
        return PIPE.request(number, "p5e", method=method, asker=number, side=side.name if side else None,
                            args=[plain(each) for each in arguments])
    finally:
        del asker
        if side is not None:
            side.done()


# ------------------------------------------------------------------ hook.format

def format_allowed_keys(found=None) -> tuple:
    return tuple(_call("format.allowed_keys", _format(found)))


def format_declaration(command, found=None) -> dict:
    return _call("format.declaration", command, _format(found))


def format_commands_in(document, found=None):
    return _call("format.commands_in", document, _format(found))


def format_answer(reason, found=None) -> dict:
    return _call("format.answer", reason, _format(found))


# ------------------------------------------------------------------ hook.handler

def _limits():
    handler = _module("hook.handler")
    return [handler.BUDGET_SECONDS, handler.CLAIM_MARGIN_SECONDS, handler.COMMIT_GRACE_SECONDS]


def _hands_side(hands):
    """The hands' answers, on a pipe of the call's own (proxy5e_side.Side)."""
    from codex_auto_resume import l10n
    from codex_auto_resume_advanced.vocabulary import HookOutcome
    from .proxy5e_side import Side
    import os

    def claim(line):
        outcome = hands.claim(line["failure"], line["turn_key"], line["now"])
        return None if outcome is None else str(HookOutcome(outcome)) if isinstance(outcome, str) else repr(outcome)

    return Side({
        "armed": lambda _line: bool(hands.armed()),
        "settings": lambda _line: hands.settings(),
        "latest": lambda line: hands.latest(line["thread"]),
        "claim": claim,
        "clock": lambda _line: hands.clock(),
        "variable": lambda line: os.environ.get(line["variable"]),
        "languages": lambda _line: list(l10n._windows_preferred()),
    })


def handler_pick(document):
    if not isinstance(document, dict):
        return None

    def get(line):
        key = line["key"]
        return {"found": True, "value": document[key]} if key in document else {"found": False}
    return _call("handler.pick", get=get)


def handler_read_input(stream):
    handler = _module("hook.handler")
    try:
        data = stream.read(handler.MAX_INPUT + 1)
    except (OSError, ValueError):
        return None
    if not isinstance(data, (bytes, bytearray)):
        return None
    return _call("handler.read_input", list(bytes(data)))


def handler_stop_of(picked):
    found = _call("handler.stop_of", picked if isinstance(picked, dict) else None, isinstance(picked, dict))
    return None if found is None else tuple(found)


def handler_turn_key(turn_id) -> str:
    return _call("handler.turn_key", str(turn_id))


def handler_decide(picked, hands, *, started=None, claiming=None):
    side = _hands_side(hands)
    found = _call("handler.decide", picked if isinstance(picked, dict) else None, started, _limits(), side=side)
    if claiming is not None and found["claiming"]:
        claiming.set()
    return found["reason"]


def handler_main(argv=None, *, stdin=None, stdout=None, hands=None) -> int:
    handler = _module("hook.handler")
    stdin = stdin if stdin is not None else getattr(sys.stdin, "buffer", sys.stdin)
    stdout = stdout if stdout is not None else getattr(sys.stdout, "buffer", sys.stdout)
    try:
        data = stdin.read(handler.MAX_INPUT + 1)
        data = list(bytes(data)) if isinstance(data, (bytes, bytearray)) else None
    except (OSError, ValueError):
        data = None
    side = _hands_side(hands) if hands is not None else None
    if hands is None:
        # the live hands (Hands.live: this PC's state, Codex home and claim) are never made through the proxy
        raise RuntimeError("the Stop hook's live hands are not made through the advanced proxy")
    found = _call("handler.main", list(sys.argv[1:] if argv is None else argv), data, _limits(), side=side)
    written = bytes(found["written"])
    if written:
        try:
            stdout.write(written)
            stdout.flush()
        except (OSError, ValueError):
            return 0
    return found["code"]


# ------------------------------------------------------------------ control.hookplugin

def _paths(paths):
    return str(paths.home)


def _home(codex_home):
    return None if codex_home is None else str(codex_home)


def _files():
    """{"write": bool, "remove": bool}: whether the test replaced the one write or the one removal (asked then)."""
    module = _module("control.hookplugin")
    return {"write": module.WRITER is not _reference("control.hookplugin", "write_declaration")
            and module.WRITER is not hookplugin_write_declaration,
            "remove": module.REMOVER is not _reference("control.hookplugin", "remove_declaration")
            and module.REMOVER is not hookplugin_remove_declaration}


def _file_answers():
    module = _module("control.hookplugin")

    def write(line):
        module.WRITER(Path(line["path"]), line["document"])
        return {}

    def remove(line):
        module.REMOVER(Path(line["path"]))
        return {}
    return {"writer": write, "remover": remove}


def hookplugin_launcher(paths) -> Path:
    return Path(_call("hookplugin.launcher", _paths(paths)))


def hookplugin_target(root, found=None):
    found = _call("hookplugin.target", str(root), _format(found))
    return None if found is None else Path(found)


def hookplugin_write(paths, codex_home, found=None) -> int:
    return _call("hookplugin.write", _paths(paths), _home(codex_home), _format(found), _files(), **_file_answers())


def hookplugin_remove(paths, codex_home, found=None) -> int:
    return _call("hookplugin.remove", _paths(paths), _home(codex_home), _format(found), _files(), **_file_answers())


def hookplugin_present(paths, codex_home, found=None) -> bool:
    return bool(_call("hookplugin.present", _paths(paths), _home(codex_home), _format(found)))


def hookplugin_follow(paths, codex_home, armed, found=None) -> int:
    return _call("hookplugin.follow", _paths(paths), _home(codex_home), bool(armed), _format(found), _files(),
                 **_file_answers())


def hookplugin_write_declaration(path, document) -> None:
    _call("hookplugin.write_declaration", str(path), document)


def hookplugin_remove_declaration(path) -> None:
    _call("hookplugin.remove_declaration", str(path))


# ------------------------------------------------------------------ stop_hook_continuation's asked world

def _hook_home_seam(runtime, capability, code, *_arguments):
    """car-adv's StopHook asks where its declaration's upkeep writes (advserve `ops_proxy5e_hook::stop_hook`): the
    reference's `inuse.home(paths)` as the test has it - told, else its CODEX_HOME - inside the run's temp tree only
    (worlds._inside_run: a default outside it raises PermissionError, never a home of this PC)."""
    from codex_auto_resume_advanced.codex import inuse
    from .worlds import _inside_run
    found = _inside_run(inuse.home(runtime.paths), "Codex home")
    return {"home": None if found is None else str(found)}


def _register():
    from . import worlds
    worlds.SEAMS.setdefault("p5e_hook_home", _hook_home_seam)


_register()
