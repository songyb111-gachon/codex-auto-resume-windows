"""The forwarders of seat proxy5d for `compatdata`: the advanced edition's compatibility data, car-adv's
(`compatdata`) through advserve's `p5d` call (examples/advserve/ops_proxy5d/compat.rs), each with the reference's
signature.

    validate, in_force, adopt, overlay, table_for, summary, dumps, slug, evidence_path, this_product

A document comes back as the reference's dict (`{"sequence", "published_at", "expires_at", "engines": {version:
{Measurement: (Verdict, recorded_at)}}}`) and goes to car-adv as the same; a table as `{Measurement: (Verdict, engine)}`.
A refusal is the reference's `Refused` with car-adv's code. Every file read is the test's own (its state folder, its
bundled file); nothing here fetches anything.
"""
from __future__ import annotations

import os
import sys
import time

from .pipe import PIPE, plain

_MODULE = "codex_auto_resume_advanced.compatdata"


def _compat():
    return sys.modules[_MODULE]


def _vocabulary():
    return sys.modules["codex_auto_resume_advanced.vocabulary"]


def _call(method, *arguments):
    return PIPE.request(0, "p5d", method="compat." + method, args=[plain(each) for each in arguments])


def _version():
    try:
        from codex_auto_resume import __version__
    except Exception:
        return None
    return __version__ if isinstance(__version__, str) else None


def _product(product):
    """The product a document is judged for: the one handed in, else the reference's `this_product()` - car-adv's
    reading of core's `__version__` as this lane has it."""
    if product is None:
        return {"version": _version()}
    return list(product) if isinstance(product, tuple) and len(product) == 3 else None


def _path(value):
    if value is None:
        return None
    return os.fspath(value)


def _document_in(found):
    if found is None:
        return None
    vocabulary = _vocabulary()
    engines = {version: {vocabulary.Measurement(name): (vocabulary.Verdict(verdict), recorded)
                         for name, verdict, recorded in rows}
               for version, rows in found["engines"]}
    return {"sequence": found["sequence"], "published_at": found["published_at"], "expires_at": found["expires_at"],
            "engines": engines}


def _document_out(document):
    """A document dict of the reference's shape, for car-adv; None where it is none (or no such dict)."""
    if not isinstance(document, dict):
        return None
    try:
        engines = [[version, [[str(name), str(verdict), recorded] for name, (verdict, recorded) in found.items()]]
                   for version, found in document["engines"].items()]
        return {"sequence": document["sequence"], "published_at": document["published_at"],
                "expires_at": document["expires_at"], "engines": engines}
    except (KeyError, AttributeError, TypeError, ValueError):
        return None


def _rows(table):
    """The rows of `table` car-adv's table holds: `{Measurement: (Verdict, engine text)}`."""
    vocabulary = _vocabulary()
    rows = []
    for measurement, value in table.items():
        if (isinstance(measurement, vocabulary.Measurement) and isinstance(value, tuple) and len(value) == 2
                and isinstance(value[0], vocabulary.Verdict) and isinstance(value[1], str)):
            rows.append([str(measurement), str(value[0]), value[1]])
    return rows


def _table_in(table, found):
    """car-adv's table back as the reference's dict: `table`'s order, then what the data added; a row car-adv's
    table could not hold kept as it was unless the data laid a verdict on it."""
    vocabulary = _vocabulary()
    made = {vocabulary.Measurement(name): (vocabulary.Verdict(verdict), engine) for name, verdict, engine in found}
    out = dict(table)
    for measurement in list(out):
        if measurement in made:
            out[measurement] = made.pop(measurement)
    out.update(made)
    return out


def validate(raw, *, product=None) -> dict:
    # core's compat.model.decode: text is its UTF-8, anything else but bytes is not JSON
    data = raw.encode("utf-8") if isinstance(raw, str) else raw
    if not isinstance(data, (bytes, bytearray)):
        raise _compat().Refused("not_json")
    found = _call("validate", list(bytes(data)), _product(product))
    if "refused" in found:
        raise _compat().Refused(found["refused"]) from None
    return _document_in(found["ok"])


def adopt(state_dir, *, bundled=None, now=None, product=None) -> None:
    now = time.time() if now is None else now
    _call("adopt", _path(state_dir), _path(bundled), now, _product(product))


def in_force(state_dir=None, *, bundled=None, now=None, product=None):
    now = time.time() if now is None else now
    return _document_in(_call("in_force", _path(state_dir), _path(bundled), now, _product(product))["ok"])


def overlay(table, document, engine) -> dict:
    table = table if isinstance(table, dict) else {}
    found = _call("overlay", _rows(table), _document_out(document) if document else None,
                  engine if isinstance(engine, str) else None)["ok"]
    return _table_in(table, found)


def table_for(paths, engine, *, table=None, now=None) -> dict:
    table = sys.modules["codex_auto_resume_advanced.measured"].MEASURED if table is None else table
    try:
        state_dir = getattr(paths, "state_dir", None) if paths is not None else None
        now = time.time() if now is None else now
        found = _call("table_for", _path(state_dir), engine if isinstance(engine, str) else None, _rows(table), now,
                      _product(None))["ok"]
    except Exception:
        return dict(table)
    return _table_in(table, found)


def summary(document) -> dict:
    if not document:
        return {"sequence": None}
    return dict(_call("summary", _document_out(document))["ok"])


def dumps(document) -> str:
    found = _call("dumps", document)
    if "raised" in found:
        raise RecursionError("maximum recursion depth exceeded")
    return found["ok"]


def slug(version) -> str:
    return _call("slug", version)["ok"]


def evidence_path(version, measurement) -> str:
    return _call("evidence_path", version, str(measurement))["ok"]


def this_product():
    version = _version()
    if version is None:
        return None
    found = _call("product", version)["ok"]
    return None if found is None else tuple(found)
