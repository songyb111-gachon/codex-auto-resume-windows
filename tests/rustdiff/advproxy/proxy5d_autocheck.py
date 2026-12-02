"""The forwarders of seat proxy5d for `autocheck`: the automatic check's grade and its record, car-adv's (`autocheck`)
through advserve's `p5d` call (examples/advserve/ops_proxy5d/autocheck.rs), with the reference's signatures - the
private names a test calls too.

    settled, grade                     the design's rules (pure): a table `{Measurement: (Verdict, engine)}` and results
                                       `{Measurement: AutoResult}` cross as rows; a row car-adv's types cannot hold is
                                       the reference's `_hand`'s (None, None), as it reads one
    _attempt, due                      the record's first shape and when a run is due (pure)
    _path, read_record, results_for, diagnostics, _write   the record in the test's `paths.advanced_dir`, car-adv's

probe_engine, run_once, tend and the engine's children are not forwarded: they start codex.exe children, and wait for
an asked world of them (the reference's own here).
"""
from __future__ import annotations

import os
from pathlib import Path
import sys

from .pipe import PIPE, plain

_MODULE = "codex_auto_resume_advanced.autocheck"


def _autocheck():
    return sys.modules[_MODULE]


def _vocabulary():
    return sys.modules["codex_auto_resume_advanced.vocabulary"]


def _call(method, *arguments, **fields):
    found = PIPE.request(0, "p5d", method="autocheck." + method, args=[plain(each) for each in arguments], **fields)
    if "raised" in found:
        import builtins
        made = getattr(builtins, found["raised"], None)
        raise (made if isinstance(made, type) and issubclass(made, BaseException) else RuntimeError)(found["raised"])
    return found["ok"]


def _table(table):
    vocabulary = _vocabulary()
    rows = []
    for measurement, entry in (table.items() if isinstance(table, dict) else ()):
        if (isinstance(measurement, vocabulary.Measurement) and isinstance(entry, tuple) and len(entry) == 2
                and isinstance(entry[0], vocabulary.Verdict) and isinstance(entry[1], str)):
            rows.append([str(measurement), str(entry[0]), entry[1]])
    return rows


def _results(results):
    vocabulary = _vocabulary()
    rows = []
    for measurement, word in ((results or {}).items() if isinstance(results or {}, dict) else ()):
        if isinstance(measurement, vocabulary.Measurement) and str(word) in {str(each) for each in vocabulary.AutoResult}:
            rows.append([str(measurement), str(word)])
    return rows


def settled(measurement, version, table, results) -> str:
    return _call("settled", str(measurement), version if isinstance(version, str) else None, _table(table),
                 _results(results))


def grade(measurements, version, table, results) -> tuple:
    vocabulary = _vocabulary()
    found = _call("grade", [str(each) for each in measurements], version if isinstance(version, str) else None,
                  _table(table), _results(results))
    return vocabulary.CheckGrade(found[0]), found[1]


def _attempt(paths, key, tries, now) -> dict:
    return _call("attempt", key, tries, now)


def due(record, key, now) -> bool:
    return bool(_call("due", record, key, now))


def _folder(paths):
    return os.fspath(paths.advanced_dir)


def _path(paths) -> Path:
    return Path(_call("path", _folder(paths)))


def read_record(paths):
    try:
        folder = _folder(paths)
    except (OSError, ValueError, TypeError, AttributeError):
        return None
    return _call("read_record", folder)


def results_for(paths, engine) -> dict:
    if not isinstance(engine, str):
        return {}
    vocabulary = _vocabulary()
    return {vocabulary.Measurement(name): vocabulary.AutoResult(word)
            for name, word in _call("results_for", _folder(paths), engine)}


def diagnostics(paths):
    found = _call("diagnostics", _folder(paths))
    return None if found is None else dict(found)


def _write(paths, record) -> None:
    found = _call("write", record, home=os.fspath(paths.home))
    if found == "os":
        raise OSError("the advanced state directory is a link or escapes the home")
    if isinstance(found, str):
        from codex_auto_resume import config
        raise config.ConfigError(found)
