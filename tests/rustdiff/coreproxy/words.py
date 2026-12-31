"""`codex_auto_resume.l10n` under CODEX_AR_CORE=rust is
car-words' own - the catalogs (`catalog`, `text`, `fill`, `messages`, `placeholders`, `available`), the language a
process speaks (`preferred_languages`, `from_system`, `resolve`, `current`, `normalize`), the direction of a locale and
of a value (`right_to_left`, `first_strong`, `embedded`), the endonyms - each a case of `leaves.batch` that
diffs_leaves_words.py holds against the tag, and the Windows probe (`_windows_preferred`) car-platform's, sent through
coreproxy_platform.rs (`coreproxy.platform.call`, platform.py's `Forward`; the probe is its family `words`,
coreproxy_words.rs).

Where the reference's body asks another function of its module, the forward asks that module attribute - the forward,
or the test's patch of it - and only where the body would: `preferred_languages` asks `_windows_preferred` unless the
environment overrides it, `from_system` hands car-words the list `preferred_languages` gives, `resolve` asks
`from_system` for anything but an explicit locale, and `current` is `resolve(_preference, environ)` with the module
global as it is at the call (composed here as the reference composes it; nothing of it runs the reference's body).

A catalog a test replaced - DIRECTORY pointed elsewhere, `_CACHE` swapped or written - is refused (`Refused`, a limit
named by the ledger): car-words reads the catalogs it was built with, and a forward that read the test's files in Python
would be a hollow one. So is what JSON cannot carry exactly (a key or an environment value that is not text).

What stays the reference's (table.py `waits`): `set_preference` and `preference` (the module global itself),
`message` (its `text` and `current` are forwarded), `read_catalog` (a file the test names) and the private helpers.
"""
from __future__ import annotations

import inspect
import os
import sys

from . import Refused
from .platform import Forward

_NAMES = ("CODEX_AUTO_RESUME_LANG", "LC_ALL", "LC_MESSAGES", "LANG")
_FIRST = {}          # module name -> its own (DIRECTORY, _CACHE) as it loaded


def _text(value, where):
    if not isinstance(value, str):
        raise Refused("the core proxy carries %s as text only, not a %s" % (where, type(value).__name__))
    return str(value)


def _own_catalogs(module):
    """Refused where a test replaced the catalogs car-words would not read: DIRECTORY, `_CACHE` swapped or written."""
    directory, cache = _FIRST[module.__name__]
    if module.DIRECTORY != directory or module._CACHE is not cache or module._CACHE:
        raise Refused("a test's own catalogs (l10n.DIRECTORY or l10n._CACHE replaced) are not car-words'")


def _environment(environ):
    """The four names the reference reads (`environ.get(name)`), as text; `None` is this process's environment."""
    environ = os.environ if environ is None else environ
    found = {}
    for name in _NAMES:
        value = environ.get(name)
        if value is not None:
            found[name] = _text(value, "an environment value")
    return found


def _windows(module, env):
    """The module's own `_windows_preferred()` (the forward, or a test's patch), asked only where the reference asks it:
    no override in the environment."""
    if (env.get("CODEX_AUTO_RESUME_LANG") or "").strip():
        return []
    return [_text(tag, "a language tag") for tag in module._windows_preferred()]


def _locale(locale):
    """A locale the reference looks up with `in LOCALES`: text as itself, anything else is not one (DEFAULT)."""
    return str(locale) if isinstance(locale, str) else "en"


def _catalog(values, module):
    _own_catalogs(module)
    return [_locale(values[0])]


def _text_of(values, module):
    """text(key, locale, **fields): each field as the text `fill` reads it (`str(supplied)`)."""
    _own_catalogs(module)
    key, locale, fields = values
    return [_text(key, "a catalog key"), _locale(locale), {name: str(supplied) for name, supplied in fields.items()}]


def _fill(values, module):
    value, fields = values
    return [_text(value, "the value filled"), {name: str(supplied) for name, supplied in fields.items()}]


def _plain_text(values, module):
    return [_text(values[0], "the value")]


def _available(values, module):
    _own_catalogs(module)
    return []


def _nothing(values, module):
    return []


def _preferred(values, module):
    """preferred_languages(environ): the environment, and Windows' list through the module's own `_windows_preferred`."""
    env = _environment(values[0])
    return [env, _windows(module, env)]


def _from_system(values, module):
    """from_system(environ): the first of the module's own `preferred_languages(environ)` (the forward, or a test's
    patch), handed to car-words as the whole list (no environment: its list is that one)."""
    return [{}, [_text(tag, "a language tag") for tag in module.preferred_languages(values[0])]]


def _preference(preference):
    return str(preference) if isinstance(preference, str) else None


def _asks_windows(preference):
    """Whether `resolve` follows Windows for this stored value: anything but an explicit locale does."""
    return not (isinstance(preference, str) and preference.strip() and preference.strip() != "system")


def _explicit(values, module):
    """resolve(preference, environ) for an explicit locale: car-words' own (it reads neither the environment nor
    Windows)."""
    return [_preference(values[0]), {}, []]


def _follows_windows(values, module):
    """resolve: what follows Windows is the module's own `from_system(environ)` (the forward, or a test's patch), as the
    reference's body asks it; an explicit locale is car-words'."""
    if _asks_windows(values[0]):
        return True, module.from_system(values[1])
    return False, None


def _current(values, module):
    """current(environ) is `resolve(_preference, environ)`: the module's own `resolve` (the forward, or a test's patch)
    with the global as it is at the call. Composed here as the reference composes it; nothing of it is Python product."""
    return True, module.resolve(module._preference, values[0])


def _shown(values, module):
    """first_strong(value): the reference reads `str(value)`."""
    return [str(values[0])]


def _embedded(values, module):
    """embedded(value, locale): `str(value)`, and the locale as text or None (the reference asks `locale in
    RIGHT_TO_LEFT`, which no other value can be)."""
    value, locale = values
    if locale is not None and not isinstance(locale, str):
        raise Refused("the core proxy carries a locale as text or None only, not a %s" % type(locale).__name__)
    return [str(value), None if locale is None else str(locale)]


def _hashable_locale(values, module):
    """right_to_left(locale): text, or None (False). Anything else is refused, not judged."""
    locale = values[0]
    if locale is not None and not isinstance(locale, str):
        raise Refused("the core proxy carries a locale as text or None only, not a %s" % type(locale).__name__)
    return [None if locale is None else str(locale)]


def _tag(values, module):
    """normalize(tag): text crosses as itself; what is not text is None in the reference, sent as JSON's own value."""
    tag = values[0]
    if tag is None or isinstance(tag, str):
        return [None if tag is None else str(tag)]
    if type(tag) in (bool, int, float):
        return [tag]
    raise Refused("the core proxy cannot carry a %s tag exactly" % type(tag).__name__)


def _frozen(value, module):
    return frozenset(value)


def _tuple(value, module):
    return tuple(value)


class _L10n(Forward):
    """A forward of l10n: the module's own DIRECTORY and `_CACHE` noted as it loads (what `_own_catalogs` holds a call
    to), a KeyError that names the key, as the reference's `KeyError(key)` does (the case answers the class), and
    `local`: where the reference's body only asks another function of its module, that function is asked (`local`
    answers `(True, value)`), never the reference's body."""

    def __init__(self, family, case, encode=None, decode=None, local=None):
        super().__init__(family, case, encode, decode)
        self.local = local

    def __coreproxy_install__(self, reference):
        module = sys.modules[reference.__module__]
        _FIRST.setdefault(module.__name__, (module.DIRECTORY, module._CACHE))
        forwarded = super().__coreproxy_install__(reference)
        signature = inspect.signature(reference)
        local = self.local

        def keyed(*args, **kwargs):
            if local is not None:
                bound = signature.bind(*args, **kwargs)
                bound.apply_defaults()
                done, value = local(list(bound.arguments.values()), module)
                if done:
                    return value
            try:
                return forwarded(*args, **kwargs)
            except KeyError as error:
                if error.args:
                    raise
                raise KeyError(args[0] if args else kwargs.get("key")) from None

        for name in ("__name__", "__qualname__", "__doc__", "__module__", "__wrapped__", "__coreproxy__"):
            setattr(keyed, name, getattr(forwarded, name))
        return keyed


l10n_windows_preferred = _L10n("words", "l10n.windows_preferred", encode=_nothing)
l10n_preferred_languages = _L10n("leaves", "l10n.preferred_languages", encode=_preferred)
l10n_from_system = _L10n("leaves", "l10n.from_system", encode=_from_system)
l10n_resolve = _L10n("leaves", "l10n.resolve", encode=_explicit, local=_follows_windows)
l10n_current = _L10n("leaves", "l10n.resolve", local=_current)
l10n_catalog = _L10n("leaves", "words.catalog", encode=_catalog)
l10n_text = _L10n("leaves", "words.text", encode=_text_of)
l10n_fill = _L10n("leaves", "words.fill", encode=_fill)
l10n_messages = _L10n("leaves", "words.messages", encode=_catalog)
l10n_placeholders = _L10n("leaves", "words.placeholders", encode=_plain_text, decode=_frozen)
l10n_available = _L10n("leaves", "l10n.available", encode=_available, decode=_tuple)
l10n_normalize = _L10n("leaves", "l10n.normalize", encode=_tag)
l10n_right_to_left = _L10n("leaves", "l10n.right_to_left", encode=_hashable_locale)
l10n_first_strong = _L10n("leaves", "l10n.first_strong", encode=_shown)
l10n_embedded = _L10n("leaves", "l10n.embedded", encode=_embedded)
l10n_offered_endonyms = _L10n("leaves", "l10n.offered_endonyms", encode=_nothing)

# reference name -> this module's forwarder (table.py's row for codex_auto_resume.l10n)
L10N = {name: "words.l10n_" + name.lstrip("_") for name in (
    "_windows_preferred", "preferred_languages", "from_system", "resolve", "current", "catalog", "text", "fill",
    "messages", "placeholders", "available", "normalize", "right_to_left", "first_strong", "embedded",
    "offered_endonyms")}

# Every forwarded function (module.function), as reach counts it and CAR_COREPROXY_FAULT names it.
FORWARDED = tuple("l10n." + name for name in L10N)
FAULTS = FORWARDED
