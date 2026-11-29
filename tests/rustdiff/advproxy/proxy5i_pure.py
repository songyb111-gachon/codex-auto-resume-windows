"""Seat proxy5i: module functions of the advanced package a test calls by name, car-adv's (advserve `p5i`,
ops_proxy5i.rs):

    engine.continued   handed(row), words_pass(words)
    state.prompts      next_slot(row)
    state.schema       hourly_bound(connection) - the stored `meta` statement read on the test's own connection as the
                       reference reads it (one SELECT of sqlite_master), the rule over it car-adv's
"""
from __future__ import annotations

from .pipe import PIPE, plain


def _request(method, **fields):
    from .proxy5i_retries import _PURE_SESSION
    return PIPE.request(_PURE_SESSION, "p5i", method=method, **fields)


def handed(row):
    if not isinstance(row, dict):
        raise AttributeError("'%s' object has no attribute 'get'" % type(row).__name__)
    return _request("continued.handed", row=plain(row))


def words_pass(words) -> bool:
    return bool(_request("continued.words_pass", words=plain(words)))


def next_slot(row):
    return _request("prompts.next_slot", row=plain(dict(row)))


def hourly_bound(connection):
    stored = connection.execute("SELECT sql FROM sqlite_master WHERE type='table' AND name='meta'").fetchone()
    return _request("schema.hourly_bound", stored=None if stored is None else stored[0])
