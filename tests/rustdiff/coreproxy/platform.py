"""Seat coreproxy-platform (TESTS-RUST-DESIGN 8 row 3d): the platform, surface and watcher modules' functions under
CODEX_AR_CORE=rust are answered by their Rust crates through car-harness (coreproxy_platform.rs), each a case of the
batch the diff families already prove (`policy.batch` = car-policy, `leaves.batch` = car-config/car-machine/car-policy's
leaves, `surface.batch` = car-surface).

A forwarded name is a module function: as the module loads, `patch` hands the reference's function to `Forward`'s
`__coreproxy_install__`, which returns a function of the same name and signature that

* binds its arguments to the reference's signature (a wrong call raises the reference's TypeError),
* sends them as JSON (`plain`, the store's: an enum as its value, a tuple, a set or a generator as a list; `encode` where
  a case reads a value of its own shape, a dataclass's fields),
* asks car-harness `coreproxy.platform.call` {method, family, case, args}, whose answer is the case's own `{"ok": value}`
  or `{"error": class}`,
* raises the error as the reference's class (the module's, then builtins'), and returns the value as the reference
  returns it (`decode`: an enum member, a dataclass).

Nothing falls back to the reference: a case the harness does not know ("NotPorted:...") is Refused, never answered by
Python (a hollow forward, the brief's worst outcome). What a test patches inside the reference (a module's `_call`,
`subprocess.run`, `ctypes.WinDLL`) is never reached by a forward: such names stay the reference's (table.py `waits`), and
every case forwarded here is a pure function of its arguments - no registry, no process list, no power call, no toast
reaches Windows from it (car-harness runs every CAR_NO_REAL_* guard all the same).

`method` - the module's last part and the function's name ("poweraction.decide") - is what reach counts and what the
mutation switch names (CAR_COREPROXY_FAULT=poweraction.decide: that case's answer changed, coreproxy_platform.rs).
"""
from __future__ import annotations

import builtins
import dataclasses
import inspect
import sys

from . import PIPE, Refused
from .store import plain

CALL = "coreproxy.platform.call"


def _raised(answer, module):
    """The reference's exception for a case's `{"error": class, ...}`; Refused for a case car-harness does not have."""
    name = str(answer.get("error"))
    if name.startswith("NotPorted"):
        return Refused("car-harness has no case for this forward: %s" % name)
    found = getattr(module, name, None) or getattr(builtins, name, None)
    if not (isinstance(found, type) and issubclass(found, BaseException)):
        return RuntimeError("%s: %s" % (name, answer.get("message", "")))
    message = answer.get("message")
    return found(message) if message is not None else found()


class Forward:
    """One forwarded function: the batch `family` and its `case` name, with how its arguments are sent (`encode`, given
    the bound arguments and the reference's module) and its answer read back (`decode`, given the value and the module)."""

    def __init__(self, family, case, encode=None, decode=None):
        self.family, self.case, self.encode, self.decode = family, case, encode, decode

    def __coreproxy_install__(self, reference):
        spec = self
        signature = inspect.signature(reference)
        module = sys.modules[reference.__module__]
        method = "%s.%s" % (module.__name__.rpartition(".")[2], reference.__name__)

        def forwarded(*args, **kwargs):
            bound = signature.bind(*args, **kwargs)      # the reference's TypeError for a call it would refuse
            bound.apply_defaults()
            values = list(bound.arguments.values())
            sent = spec.encode(values, module) if spec.encode else [plain(value) for value in values]
            answer = PIPE.request(CALL, method=method, family=spec.family, case=spec.case, args=sent)
            if not isinstance(answer, dict):
                raise Refused("car-harness answered %r to %s" % (answer, method))
            if "error" in answer:
                raise _raised(answer, module)
            value = answer.get("ok")
            return spec.decode(value, module) if spec.decode else value

        forwarded.__name__ = reference.__name__
        forwarded.__qualname__ = reference.__qualname__
        forwarded.__doc__ = reference.__doc__
        forwarded.__module__ = reference.__module__
        forwarded.__wrapped__ = reference
        forwarded.__coreproxy__ = method
        return forwarded


def _member(kind):
    """The answer as the reference's enum member of `kind` (a module attribute), None as None."""
    def decode(value, module):
        return None if value is None else getattr(module, kind)(value)
    return decode


def _fields(values, module):
    """A dataclass argument (poweraction.Facts) as the mapping of its fields the case reads (policy.rs `facts`)."""
    facts = values[0]
    return [{field.name: plain(getattr(facts, field.name)) for field in dataclasses.fields(facts)}]


def _decision(value, module):
    """policy.rs `power.decide`'s [verdict, word, saw_open] as the reference's Decision, its word the reference's member
    (a PowerWait or a PowerEnd; OFF's words are the module's plain constants)."""
    verdict, word, saw = value
    if word is not None:
        for kind in (module.PowerWait, module.PowerEnd):
            if word in kind._value2member_map_:
                word = kind(word)
                break
    return module.Decision(verdict, word, saw)


# ------------------------------------------------------------------ codex_auto_resume.poweraction (car-policy)
# Every pure step of the power action's decision (policy.rs "power.*", diffs_settings_policy's cases).
power_read_document = Forward("policy", "power.read_document")
power_blank = Forward("policy", "power.blank")
power_view = Forward("policy", "power.view")
power_for_tasks = Forward("policy", "power.for_tasks")
power_choice_problem = Forward("policy", "power.choice_problem")
power_is_member = Forward("policy", "power.is_member")
power_is_open = Forward("policy", "power.is_open")
power_classify = Forward("policy", "power.classify", decode=_member("PowerClass"))
power_met = Forward("policy", "power.met")
power_newest = Forward("policy", "power.newest")
power_decide = Forward("policy", "power.decide", encode=_fields, decode=_decision)
power_judge_activity = Forward("policy", "power.judge_activity", decode=_member("PowerWait"))
power_judge_presence = Forward("policy", "power.judge_presence", decode=_member("PowerWait"))
power_countdown_holds = Forward("policy", "power.countdown_holds")

POWERACTION = {name: "platform.power_" + name for name in (
    "read_document", "blank", "view", "for_tasks", "choice_problem", "is_member", "is_open", "classify", "met",
    "newest", "decide", "judge_activity", "judge_presence", "countdown_holds")}

# ------------------------------------------------------------------ codex_auto_resume.power (car-policy, the watcher's sleep)
# The keep-awake and after-sleep settings read, and what fell due while asleep (classify.rs "power.*" in leaves.batch).
sleep_keep_awake = Forward("leaves", "power.keep_awake")
sleep_awake_cap = Forward("leaves", "power.awake_cap")
sleep_sleep_threshold = Forward("leaves", "power.sleep_threshold")
sleep_waits_for_network = Forward("leaves", "power.waits_for_network")
sleep_listens = Forward("leaves", "power.listens")
sleep_asleep = Forward("leaves", "power.asleep")
sleep_fell_due = Forward("leaves", "power.fell_due")
sleep_waiting = Forward("leaves", "power.waiting")
sleep_wants_awake = Forward("leaves", "power.wants_awake")

POWER = {name: "platform.sleep_" + name for name in (
    "keep_awake", "awake_cap", "sleep_threshold", "waits_for_network", "listens", "asleep", "fell_due", "waiting",
    "wants_awake")}

# Every forwarded method name (module.function), as reach counts it and CAR_COREPROXY_FAULT names it.
FORWARDED = tuple(["poweraction." + name for name in POWERACTION] + ["power." + name for name in POWER])
