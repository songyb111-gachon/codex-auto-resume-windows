"""`statement.Catalogs` forwarded (seat proxy3, step 4): one directory of catalogs, its rendering car-adv's
(`car_adv::statement::Catalogs`, advserve `op` statement.*), with the reference's constructor and names.

Every call asks advserve with the directory and the process's current locale (`l10n.current()` at the call, as the
reference reads it): the catalog and the Advanced page's words come back as pairs in their files' order and are given
back as the reference's dicts; `text`, `badge`, `missing`, `complete_in` and `statement` are car-adv's answers. `own`
is core's `l10n.read_catalog` of one file, as the reference calls it (core's rule, not the edition's).

What the reference keeps that car-adv does not: the per-locale cache of `catalog`. car-adv reads the files at each
call, so a file a test rewrites after a first read is read again here - named in docs/rust/GROUNDWORK.md "Seat proxy3".
"""
from __future__ import annotations

from pathlib import Path
import sys

from .pipe import PIPE, plain

_DEFAULT = object()


def _reference():
    return sys.modules["codex_auto_resume_advanced.statement"]


def _current():
    from codex_auto_resume import l10n
    return l10n.current()


def _op(name, *arguments):
    return PIPE.request(0, "op", op=name, args=[plain(each) for each in arguments])


def _pairs(found) -> dict:
    return {key: value for key, value in found}


def _definition(definition):
    from .runtime import _shipped, dump_def
    return dump_def(definition, _shipped(definition.make))


class Catalogs:
    """`statement.Catalogs(directory=DIRECTORY)`, car-adv's."""

    def __init__(self, directory=_DEFAULT):
        self._directory = None if directory is _DEFAULT else Path(directory)
        self._cache = {}

    @property
    def directory(self):
        # the package's own folder where none was named, read when asked (the module may still be loading)
        return self._directory if self._directory is not None else Path(_reference().DIRECTORY)

    @directory.setter
    def directory(self, value):
        self._directory = Path(value)

    def _where(self):
        return str(self.directory), _current()

    def own(self, locale) -> dict:
        from codex_auto_resume import l10n
        return l10n.read_catalog(self.directory / ("%s.json" % locale))

    def catalog(self, locale) -> dict:
        return _pairs(_op("statement.catalog", *self._where(), locale)["catalog"])

    def words(self, locale=None) -> dict:
        return _pairs(_op("statement.catalog", *self._where(), locale)["words"])

    def text(self, name, locale=None, **fields):
        return _op("statement.text", *self._where(), name, locale,
                   [[key, str(value)] for key, value in fields.items()])

    def badge(self, on, locale=None, *, loaded=True):
        return _op("statement.badge", *self._where(), on, locale, bool(loaded))

    def _missing(self, definition):
        return _op("statement.missing", *self._where(), _definition(definition))

    def missing(self, definition) -> list:
        return [tuple(each) for each in self._missing(definition)["missing"]]

    def complete_in(self, definition, locale) -> bool:
        found = dict((each[0], each[1]) for each in self._missing(definition)["complete_in"])
        if locale in found:
            return bool(found[locale])
        return all(held != locale for held, _field in self.missing(definition))

    def statement(self, definition, locale=None, *, warnings=()) -> dict:
        return _op("statement.statement", *self._where(), _definition(definition), locale,
                   [str(each) for each in warnings])


CATALOGS = Catalogs()
