"""Seat coreproxy-settings (TESTS-RUST-DESIGN 8 row 3c): the functions of `codex_auto_resume.settings` (and of
`settings_schema`, `config`, `managed`, `ownvalues`) under CODEX_AR_CORE=rust are car-policy's and car-config's own
(car-harness coreproxy_settings.rs), answered from the arguments the test passed.

A forwarded function binds its arguments to the reference's signature first (the reference's TypeError for a call it
would refuse), sends them as JSON, and raises what the Rust side raises as the reference's class. Nothing falls back to
the reference: an argument JSON cannot carry exactly (a tuple, a set, a Path inside a settings dict, an object) is
refused with `Refused` - a limit of the proxy, named by the ledger - never converted into something the reference would
have read differently, and never answered from Python. The file a call reads or writes is read and written by Rust, from
the path the test wrote: no Python copy of a settings file answers in its place.

The constants, tables and validators of the module (FIELDS, RANGES, OWN, the words, SettingsError and Unreadable
themselves) are the reference's data; what runs on Rust is each function that decides, reads or writes.
"""
from __future__ import annotations

import builtins
import enum
import importlib
import inspect
import logging
import os
from pathlib import Path
import sqlite3
import sys

from . import PIPE, Refused

CALL = "coreproxy.settings.call"
# What the reference returns as a tuple, which JSON carries as a list.
TUPLES = {"settings.timing_ladder"}
# The module a function's own exceptions are looked up in.
_MODULE = "codex_auto_resume.settings"


def _asked_language():
    return importlib.import_module("codex_auto_resume.l10n").current()


PIPE.asks["coreproxy.language"] = _asked_language


def exact(value, where="argument"):
    """`value` as JSON carries it exactly, or Refused: the core proxy never reads a value another way than the reference."""
    if value is None or type(value) in (bool, int, float, str):
        return value
    if isinstance(value, enum.Enum) and type(value.value) in (bool, int, float, str):
        return value.value
    if type(value) is list:
        return [exact(item, where) for item in value]
    if type(value) is dict:
        for key in value:
            if type(key) is not str:
                raise Refused("the core proxy cannot carry a non-text key (%s: %s)" % (where, type(key).__name__))
        return {key: exact(item, where) for key, item in value.items()}
    raise Refused("the core proxy cannot carry a %s exactly (%s)" % (type(value).__name__, where))


def _path(value) -> str:
    """A path argument as the Rust side reads it: the reference's own `Path(path)`, made absolute where the test's
    working folder is (the Rust side's is the repository's)."""
    return os.path.abspath(str(Path(value)))


def raised(answer, module=None):
    """The reference's exception for `{"raised", "message", ...}`, or None for a value."""
    if not (isinstance(answer, dict) and type(answer.get("raised")) is str and "message" in answer):
        return None
    module = module or importlib.import_module(_MODULE)
    name, message = answer["raised"], answer["message"]
    if name == "Unreadable" and hasattr(module, "Unreadable"):
        return module.Unreadable(answer["reason"], answer["transient"])
    if name == "ControlError":
        return module.ControlError(message, code=answer["code"])
    found = getattr(module, name, None) or getattr(builtins, name, None) or getattr(sqlite3, name, None)
    if found is UnicodeEncodeError:
        return UnicodeEncodeError("utf-8", "", 0, 1, "surrogates not allowed")
    if not (isinstance(found, type) and issubclass(found, BaseException)):
        return RuntimeError("%s: %s" % (name, message))
    return found(message) if message else found()


def request(name, *arguments, module=_MODULE):
    """One call to the Rust side: the value, or the reference's exception raised (looked up in `module`)."""
    answer = PIPE.request(CALL, name=name, args=[exact(each, name) for each in arguments], method=name)
    error = raised(answer, importlib.import_module(module))
    if error is not None:
        raise error
    return answer


def forwarder(name, reference, tuple_result=False, paths=(), prepare=None, post=None, module=_MODULE):
    """`reference` (a function of the reference's module) as the Rust side's own `name`."""
    signature = inspect.signature(reference)

    def forwarded(*args, **kwargs):
        bound = signature.bind(*args, **kwargs)
        bound.apply_defaults()
        arguments = list(bound.arguments.values())
        if prepare is not None:
            arguments = prepare(arguments)
        for index in paths:
            arguments[index] = _path(arguments[index])
        answer = request(name, *arguments, module=module)
        if post is not None:
            return post(answer)
        return tuple(answer) if tuple_result and isinstance(answer, list) else answer

    forwarded.__name__ = forwarded.__qualname__ = reference.__name__
    forwarded.__doc__ = reference.__doc__
    forwarded.__module__ = reference.__module__
    forwarded.__wrapped__ = reference
    forwarded.__coreproxy__ = name
    return forwarded


class _Function:
    """What table.py names for one function: `patch` hands it the reference's function (`__coreproxy_install__`)."""

    def __init__(self, name, **options):
        self.name, self.options = name, options

    def __coreproxy_install__(self, reference):
        return forwarder(self.name, reference, tuple_result=self.name in TUPLES, **self.options)


def _fields(arguments):
    """`field_type(name)`: a name the reference's FIELDS does not hold is its KeyError, raised here, as `FIELDS[name]`."""
    fields = importlib.import_module(_MODULE).FIELDS
    if arguments[0] not in fields:
        raise KeyError(arguments[0])
    return arguments


def _describe_schema(arguments):
    """`settings_schema.describe(settings)`: the settings module itself is what the Rust side describes."""
    if arguments[0] is not importlib.import_module(_MODULE):
        raise Refused("the core proxy describes the settings module only, not %r" % type(arguments[0]).__name__)
    return []


defaults = _Function("settings.defaults")
coerce = _Function("settings.coerce")
validate_update = _Function("settings.validate_update")
whole_text = _Function("settings.whole_text")
is_custom_text = _Function("settings.is_custom_text")
field_type = _Function("settings.field_type", prepare=_fields)
timing_ladder = _Function("settings.timing_ladder")
high_limits = _Function("settings.high_limits")
theme_preference = _Function("settings.theme_preference")
design_preference = _Function("settings.design_preference")
tier_of = _Function("settings.tier_of")
category_enabled = _Function("settings.category_enabled", prepare=lambda arguments: [arguments[0], str(arguments[1])])
notification_enabled = _Function("settings.notification_enabled",
                                 prepare=lambda arguments: [arguments[0], str(arguments[1])])
describe = _Function("settings.describe")
read = _Function("settings.read", paths=(0,))
load = _Function("settings.load", paths=(0,))
kept = _Function("settings.kept", paths=(0,))
save = _Function("settings.save", paths=(0,))
update = _Function("settings.update", paths=(0,))
schema_describe = _Function("settings.describe", prepare=_describe_schema)


# ------------------------------------------------------------------------------------------------ config.py
_CONFIG = "codex_auto_resume.config"
# What config.py reads of os.environ, and nothing else: the Rust side is given exactly these.
ENVIRONMENT = ("CODEX_AUTO_RESUME_HOME", "USERPROFILE", "HOME", "HOMEDRIVE", "HOMEPATH", "CODEX_HOME", "LOCALAPPDATA",
               "CODEX_AUTO_RESUME_CODEX_EXE")
# `Paths`' attributes, in the order its __init__ sets them (car-harness coreproxy_settings_config.rs `fields_of`).
PATH_FIELDS = ("home", "state_dir", "logs_dir", "settings_file", "compat_report_file", "compat_cache_file",
               "failure_seen_file", "status_file", "self_check_file", "split_chains_file", "codex_layout_file",
               "power_action_file", "once_words_file", "edition_left_file", "advanced_dir", "accounts_dir", "log_file",
               "error_log", "codex_start_log", "entry_script", "icon_file")
PATH_METHODS = ("confined", "ensure", "owns", "claim_home", "owns_home", "owned_state_files", "owned_advanced_files",
                "owned_account_files", "owned_account_dirs", "owned_log_files")


def _environment() -> dict:
    return {name: os.environ[name] for name in ENVIRONMENT if name in os.environ}


def _held(paths, reference) -> dict:
    """A `Paths` as the Rust side rebuilds it: every attribute as text, as the object holds it now."""
    if not isinstance(paths, reference):
        raise Refused("the core proxy carries a config.Paths, not a %s" % type(paths).__name__)
    return {name: str(getattr(paths, name)) for name in PATH_FIELDS}


def _paths_install(reference):
    """The class that replaces `config.Paths`: its subclass, whose attributes and methods are car-config's."""
    module = sys.modules[reference.__module__]
    opening = inspect.signature(reference.__init__)

    def __init__(self, home=None):
        opening.bind(self, home)
        answer = request("config.paths", os.fspath(home) if home else None, str(module.PROJECT_ROOT), _environment(),
                         os.getcwd(), module=_CONFIG)
        for name in PATH_FIELDS:
            setattr(self, name, Path(answer[name]))

    namespace = {"__init__": __init__, "__module__": reference.__module__, "__qualname__": reference.__qualname__,
                 "__doc__": reference.__doc__, "__coreproxy__": "config.Paths"}

    def method(name):
        original = getattr(reference, name)
        signature = inspect.signature(original)

        def forwarded(self, *args, **kwargs):
            bound = signature.bind(self, *args, **kwargs)
            rest = [str(value) for value in list(bound.arguments.values())[1:]]
            answer = request("config." + name, _held(self, reference), *rest, os.getcwd(), module=_CONFIG)
            if isinstance(answer, list):
                return [Path(each) for each in answer]
            return answer

        forwarded.__name__ = forwarded.__qualname__ = name
        forwarded.__doc__ = original.__doc__
        forwarded.__wrapped__ = original
        forwarded.__coreproxy__ = "config." + name
        return forwarded

    for name in PATH_METHODS:
        namespace[name] = method(name)
    return type(reference.__name__, (reference,), namespace)


class Paths:
    """What table.py names: `patch` hands `_paths_install` the reference's own class."""
    __coreproxy_install__ = staticmethod(_paths_install)


def _loader(name):
    """`config.load_settings` and its two: the Paths held as text, the settings file read and written by Rust."""
    def install(reference):
        signature = inspect.signature(reference)
        module = sys.modules[reference.__module__]

        def forwarded(*args, **kwargs):
            bound = signature.bind(*args, **kwargs)
            paths, *rest = bound.arguments.values()
            answer = request("config." + name, _held(paths, module.Paths), *rest, os.getcwd(), module=_CONFIG)
            return answer

        forwarded.__name__ = forwarded.__qualname__ = reference.__name__
        forwarded.__doc__ = reference.__doc__
        forwarded.__wrapped__ = reference
        forwarded.__coreproxy__ = "config." + name
        return forwarded

    return type("_Loader", (), {"__coreproxy_install__": staticmethod(install)})()


def _project_root(_arguments):
    return [str(importlib.import_module(_CONFIG).PROJECT_ROOT)]


def _with_environment(arguments):
    return [_environment(), os.getcwd()]


def _version_install(reference):
    """`config.version()`: car-config's, with its once-per-process warning logged here, as the reference logs it."""
    module = sys.modules[reference.__module__]

    def version():
        answer = request("config.version", str(module.PROJECT_ROOT), not module._reported, module=_CONFIG)
        warning = answer["warning"]
        if warning is not None:
            reason = warning[:-len("; the product version is shown as unknown")]
            module._reported.add(reason)
            logging.getLogger(module.__name__).warning("%s; the product version is shown as unknown", reason)
        return answer["version"]

    version.__doc__ = reference.__doc__
    version.__wrapped__ = reference
    version.__coreproxy__ = "config.version"
    return version


class _Version:
    __coreproxy_install__ = staticmethod(_version_install)


load_settings = _loader("load_settings")
save_settings = _loader("save_settings")
update_settings = _loader("update_settings")
is_link = _Function("config.is_link", module=_CONFIG, paths=(0,))
installed_home = _Function("config.installed_home", module=_CONFIG, prepare=_project_root)
read_version = _Function("config.read_version", module=_CONFIG, paths=(0,))
codex_home = _Function("config.codex_home", module=_CONFIG, prepare=_with_environment, post=Path)
codex_bin_dir = _Function("config.codex_bin_dir", module=_CONFIG, prepare=_with_environment, post=Path)
candidate_codex_exes = _Function("config.candidate_codex_exes", module=_CONFIG, prepare=_with_environment,
                                 post=lambda answer: [Path(each) for each in answer])
version = _Version()


# ------------------------------------------------------------------------------------------------ managed.py
_MANAGED = "codex_auto_resume.managed"


def _managed_dict(held) -> dict:
    """A `Managed` as the Rust side reads it (car-harness bridge.rs `managed_of`): its seven fields."""
    module = importlib.import_module(_MANAGED)
    if not isinstance(held, module.Managed):
        raise Refused("the core proxy carries a managed.Managed, not a %s" % type(held).__name__)
    return {"disable_auto_resume": held.disable_auto_resume, "force_observe_only": held.force_observe_only,
            "disable_update_check": held.disable_update_check, "disable_status_file": held.disable_status_file,
            "max_recovery_attempts": held.max_recovery_attempts,
            "quiet_hours": [dict(window) for window in held.quiet_hours],
            "disable_power_action": held.disable_power_action}


def _pairs(places):
    """`parse(places)`: each place's `(data, type)` entry is a tuple, which JSON carries as a pair; a list in its place the
    reference does not read as an entry, and Rust would - so a list is refused, never carried."""
    if places is None:
        return []
    if type(places) not in (list, tuple):
        raise Refused("the core proxy reads the places as a list or tuple of mappings")
    carried = []
    for place in places:
        if not isinstance(place, dict):
            carried.append(None)
            continue
        entries = {}
        for name, entry in place.items():
            if type(name) is not str:
                raise Refused("the core proxy cannot carry a non-text value name")
            if type(entry) is tuple:
                entries[name] = [exact(item, "places") for item in entry]
            elif type(entry) is list:
                raise Refused("the core proxy reads a pair as the registry's tuple; a list is no entry of the reference's")
            else:
                entries[name] = exact(entry, "places")
        carried.append(entries)
    return carried


def _managed_object(answer):
    module = importlib.import_module(_MANAGED)
    return module.Managed(
        disable_auto_resume=answer["disable_auto_resume"], force_observe_only=answer["force_observe_only"],
        disable_update_check=answer["disable_update_check"], disable_status_file=answer["disable_status_file"],
        max_recovery_attempts=answer["max_recovery_attempts"], quiet_hours=tuple(answer["quiet_hours"]),
        disable_power_action=answer["disable_power_action"])


def _of_managed(arguments, at):
    arguments = list(arguments)
    arguments[at] = _managed_dict(arguments[at])
    return arguments


managed_parse = _Function("managed.parse", module=_MANAGED, prepare=lambda arguments: [_pairs(arguments[0])],
                          post=_managed_object)
managed_fields = _Function("managed.fields", module=_MANAGED, prepare=lambda arguments: _of_managed(arguments, 0),
                           post=frozenset)
managed_ceilings = _Function("managed.ceilings", module=_MANAGED, prepare=lambda arguments: _of_managed(arguments, 0))
managed_clamp = _Function("managed.clamp", module=_MANAGED, prepare=lambda arguments: _of_managed(arguments, 1))
managed_admit = _Function("managed.admit", module=_MANAGED, prepare=lambda arguments: _of_managed(arguments, 2),
                          post=tuple)
managed_quiet_sources = _Function("managed.quiet_sources", module=_MANAGED,
                                  prepare=lambda arguments: _of_managed(arguments, 1), post=tuple)
managed_quiet_window = _Function("managed.quiet_window", module=_MANAGED)


# ------------------------------------------------------------------------------------------------ ownvalues.py
_OWNVALUES = "codex_auto_resume.ownvalues"


def _spec_name(spec) -> str:
    """The field a `ownvalues.Own` is the spec of: the Rust side holds the specs by field, as the reference's table
    does (`settings.OWN`); a spec that no field of the table holds is refused."""
    table = importlib.import_module(_MODULE).OWN
    for name, held in table.items():
        if held is spec or held == spec:
            return name
    raise Refused("the core proxy carries the specs of settings.OWN only")


def _by_field(arguments):
    arguments = list(arguments)
    arguments[0] = _spec_name(arguments[0])
    return arguments


def _measured_install(reference):
    """`ownvalues.amount(spec, value)`: the number a value measures, a clock minute, or the set of days."""
    def amount(spec, value):
        answer = request("own.amount", _spec_name(spec), value, module=_OWNVALUES)
        kind = spec.kind
        return frozenset(answer) if kind == importlib.import_module(_OWNVALUES).DAYS and answer is not None else answer

    amount.__doc__ = reference.__doc__
    amount.__wrapped__ = reference
    amount.__coreproxy__ = "own.amount"
    return amount


class _Amount:
    __coreproxy_install__ = staticmethod(_measured_install)


own_amount = _Amount()
own_canonical = _Function("own.canonical", module=_OWNVALUES, prepare=lambda arguments: [_spec_name(arguments[0]),
                                                                                         arguments[1],
                                                                                         list(arguments[2])])
own_published = _Function("own.published", module=_OWNVALUES, prepare=_by_field)
own_pattern = _Function("own.pattern", module=_OWNVALUES, prepare=_by_field)
own_coerce = _Function("own.coerce", module=_OWNVALUES,
                       prepare=lambda arguments: [arguments[0], arguments[1], list(arguments[2]),
                                                  _spec_name(arguments[3])])


# ------------------------------------------------------------------------------------------------ control/policy.py
_CONTROL = "codex_auto_resume.control.policy"
# The methods of `SettingsMixin` that car-control answers (car-harness coreproxy_settings_control.rs), each as its arguments
# after `self`. What stays the reference's own: table.py `waits`.
CONTROL_METHODS = ("get_settings", "stored_settings", "update_settings", "restore_defaults", "check_setting",
                   "set_conversation_message", "describe_settings", "home_suggestion", "dismiss_home_suggestion")


def _world(control, homes=False) -> dict:
    """The answers car-control asks of its world, as this process's own functions give them now - the bridge diffs' world
    (bridgeworld.py): a test that stands in for one of them (the policy keys, the clock, the install lock) is read here."""
    import time
    config = importlib.import_module("codex_auto_resume.config")
    l10n = importlib.import_module("codex_auto_resume.l10n")
    state = importlib.import_module("codex_auto_resume.control.state")
    windows = importlib.import_module("codex_auto_resume.windows")
    world = {"now": time.time(), "codex_home": str(config.codex_home()), "version": config.version(),
             "managed": _managed_dict(control.managed()), "superseded": bool(state.superseded()),
             "environ": dict(os.environ), "languages": list(l10n._windows_preferred()),
             "installed": config.installed_home() is not None, "install_in_progress": windows.install_in_progress(),
             "watcher_running": False}
    if homes:
        userenv = importlib.import_module("codex_auto_resume.win.userenv")
        homefind = importlib.import_module("codex_auto_resume.homefind")
        world["account_codex_home"] = userenv.codex_home()
        world["app_homes"] = list(homefind.app_homes())
    return world


def _control_install(reference):
    """The class that replaces `control.policy.SettingsMixin`: its subclass, the methods car-control's own."""
    module = sys.modules[reference.__module__]
    config = importlib.import_module(_CONFIG)

    def method(name):
        original = getattr(reference, name)
        signature = inspect.signature(original)

        def forwarded(self, *args, **kwargs):
            bound = signature.bind(self, *args, **kwargs)
            rest = list(bound.arguments.values())[1:]
            plug = self.plug
            if not getattr(plug, "null", False):
                raise Refused("the core proxy carries the standard edition's plug only (a plug of its own answers in "
                              "Python, which car-control cannot ask)")
            answer = request("control." + name, _held(self.paths, config.Paths), os.getcwd(),
                             _world(self, homes=name.endswith("home_suggestion")), str(config.PROJECT_ROOT), *rest,
                             module=_CONTROL)
            return answer

        forwarded.__name__ = forwarded.__qualname__ = name
        forwarded.__doc__ = original.__doc__
        forwarded.__wrapped__ = original
        forwarded.__coreproxy__ = "control." + name
        return forwarded

    namespace = {"__module__": reference.__module__, "__qualname__": reference.__qualname__,
                 "__doc__": reference.__doc__, "__coreproxy__": "control.SettingsMixin"}
    for name in CONTROL_METHODS:
        namespace[name] = method(name)
    return type(reference.__name__, (reference,), namespace)


class SettingsMixin:
    """What table.py names: `patch` hands `_control_install` the reference's own mixin."""
    __coreproxy_install__ = staticmethod(_control_install)
