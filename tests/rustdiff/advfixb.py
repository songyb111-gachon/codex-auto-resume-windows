"""Seat fixb (stage 2, the audit's FIX groups in car-adv): the runtime and surface scenarios of F16 and F20, run as
advsurface.py runs its own - once as the v0.6.26 tag ships, once with tests/rustdiff/shim.py installed under
CODEX_AR_CORE=rust so the runtime, its state and every surface are car-adv's (advserve) - one line per answer.

F16: two tended capabilities standing off, the first one's `make` raising: the tag lets it out of the whole tick (and
the other is never tended); car-adv fails that capability's tend alone and tends the other, every tick.
F20: the four surfaces the tag let raise out of the bridge - advanced-reset-go-on over a state that cannot be read,
advanced-chat-read / advanced-conversations / advanced-steer / advanced-prompt-follow with a Codex home that cannot be
named, advanced-prompt-add naming a kept picture by a list - each refused by car-adv with its closed code.

The script is advsurface.SCRIPT's own head (its helpers, `make`, `arm`, `bridge`) and the scenarios below; every home is
the run's scratch profile (CODEX_HOME), so no Codex of this PC is read.
"""
from __future__ import annotations

from rustdiff import advref
from rustdiff.advsurface import PRELUDE_RUST, SCRIPT as SURFACE, SHIM, advserve

MARK = "# ---------------------------------------------------------------- 1. nothing on"
HEAD = SURFACE[:SURFACE.index(MARK)]

SCENARIOS = r'''
from unittest import mock
from codex_auto_resume.domain.plug import Point
from codex_auto_resume_advanced.codex import inuse
from codex_auto_resume_advanced.registry import CapabilityDef, Ceilings
from codex_auto_resume_advanced.state import StateError

# ---------------------------------------------------------------- F16: a tended capability whose make raises
tended = []


def raising_make(paths):
    raise RuntimeError("words never said")


class Tends:
    def tend(self, view):
        tended.append(1)
        return DEFER


def tending_make(paths):
    return Tends()


COMPAT = "not_loaded_recovery"
F16 = tuple(CapabilityDef(id=name, points=frozenset({Point.TICK, Point.GATES}), revision=1, departs_from=("A11",),
                          compat=COMPAT, ceilings=Ceilings(per_day=3, per_conversation=2), journal_prefix=prefix,
                          make=made, codes=("woke", "slept"))
            for name, prefix, made in (("compact_continue", "cc", raising_make), ("headless_run", "hr", tending_make)))
f16_view = {"status": "ok", "engine": {"found": True, "version": ENGINE},
            "capabilities": {COMPAT: {"state": "COMPATIBLE", "reason": "local_checks_passed"}}}
f16_paths = config.Paths(profile / "f16")
f16_paths.ensure()
f16 = Runtime(f16_paths, registry=Registry(F16), clock=lambda: NOW, policy=lambda: policy.NONE,
              view=lambda: f16_view, measured=lambda: {}, catalogs=statement.CATALOGS)
for number in (1, 2):
    try:
        answer = f16.tick(None)
        print("F16.tick%d %s" % (number, "DEFER" if answer is DEFER else type(answer).__name__), flush=True)
    except Exception as error:
        print("F16.tick%d RAISED %s" % (number, type(error).__name__), flush=True)
    print("F16.tended%d %d" % (number, len(tended)), flush=True)

# ---------------------------------------------------------------- F20: the surfaces that raised out of the bridge
paths, runtime = make(profile / "f20")
with mock.patch.object(runtime.state, "reset_rule", side_effect=StateError("locked")):
    bridge("F20.go-on.unreadable", runtime, "advanced-reset-go-on", {"rule": 1, "generation": generation(runtime)})
bridge("F20.go-on.readable", runtime, "advanced-reset-go-on", {"rule": 1, "generation": generation(runtime)})
arm("F20.arm.chat", runtime, "codex_chat")
arm("F20.arm.queue", runtime, "prompt_queue")
arm("F20.arm.steer", runtime, "steer_send")


def no_home(paths=None):
    raise RuntimeError("Could not determine home directory.")


with mock.patch.object(inuse, "home", no_home):
    bridge("F20.chat.no-home", runtime, "advanced-chat-read", {"thread_id": THREAD})
    bridge("F20.conversations.no-home", runtime, "advanced-conversations", {})
    bridge("F20.steer.no-home", runtime, "advanced-steer", {"thread_id": THREAD, "words": "go on",
                                                             "generation": generation(runtime)})
bridge("F20.chat", runtime, "advanced-chat-read", {"thread_id": THREAD})
bridge("F20.conversations", runtime, "advanced-conversations", {})
for label, images in (("list", [{"id": [1]}]), ("dict", [{"id": {"a": 1}}]), ("text", [{"id": "abc"}])):
    bridge("F20.add.id-" + label, runtime, "advanced-prompt-add",
           {"thread_id": THREAD, "words": "hello", "trigger": "at_time", "at": NOW + 600, "images": images,
            "generation": generation(runtime)})
print("END done", flush=True)
'''


def run(rust: bool) -> tuple:
    """(the lines printed, stderr's tail, the exit code) of one lane, in a TEMP of the run's own."""
    arguments = (str(SHIM), str(advserve())) if rust else ()
    done = advref.run((PRELUDE_RUST if rust else "") + HEAD + SCENARIOS, *arguments, timeout=900,
                      private_temp=True)
    return (done.stdout.decode("utf-8", "replace").splitlines(), done.stderr.decode("utf-8", "replace")[-4000:],
            done.returncode)


def split(line: str) -> tuple:
    """(label, what it said) of one printed line: every label of these scenarios is one word."""
    label, _, said = line.partition(" ")
    return label, said
