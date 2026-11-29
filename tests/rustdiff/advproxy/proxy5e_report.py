"""The forwarders of seat proxy5e (proxy completion part 5, S7.3c's files): the compatibility report's reader and its
file as car-adv's, through advserve's `p5e` call (examples/advserve/ops_proxy5e.rs), each with the reference's
signature. What the reference reads at the time of the call - a constant a test patches (`journal.EVENT_MAX_AGE`,
`document.MAX_BYTES`), the watcher's view it is handed, the product's version and the Windows build - is read or asked
here, so a test's patch is what car-adv meets.

    report.records    read                                (car_adv::report::records::read_within)
    report.document   assemble, check, check_login, encode (car_adv::report::document)

A test that traces SQLite (`mock.patch("sqlite3.connect", side_effect=traced)`) sees car-adv's own connections: while
`sqlite3.connect` is not the module's own, advserve records each connection SQLite opens during the call (its file,
whether it is read-only) and every statement it runs (SQLite's own trace, expanded), and the reply's record is opened
again here through the test's `sqlite3.connect` - the file as a URI, `?mode=ro` where SQLite opened it read-only - and
each statement run on it, read-only, so the test's trace sees what Rust asked, never more.
"""
from __future__ import annotations

import builtins
from pathlib import Path
import sqlite3
import sys
import time

from .pipe import PIPE, plain


def _module(name):
    return sys.modules["codex_auto_resume_advanced." + name]


def _reference(module, name):
    found = getattr(_module(module), name)
    return getattr(found, "__advproxy_reference__", None) or found


class _Asker:
    """The test's side of one `p5e` call: car-adv's questions answered by `answers[name](line)`; car-adv's raise made
    the reference's class."""

    def __init__(self, **answers):
        self.answers = answers

    def answer(self, line):
        return plain(self.answers[line["name"]](line))

    def raised(self, reply):
        name, message, word = reply.get("raised"), reply.get("message") or "", reply.get("word")
        if name == "ReadRefused":
            from codex_auto_resume.ownreport.reading import ReadRefused, ReadRefusal
            return ReadRefused(ReadRefusal(word))
        if name == "DocumentRefused":
            from codex_auto_resume.ownreport.document import DocumentRefused, DocumentRefusal
            return DocumentRefused(DocumentRefusal(word))
        if name == "DocumentError":
            from codex_auto_resume.ownreport.document import DocumentError
            return DocumentError("the report is not the format's")
        made = getattr(builtins, name or "", None)
        if isinstance(made, type) and issubclass(made, BaseException):
            return made(message) if message else made()
        return RuntimeError("%s: %s" % (name, message))


def _call(method, *arguments, **answers):
    asker = _Asker(**answers)
    number = PIPE.session(asker)
    try:
        return PIPE.request(number, "p5e", method=method, asker=number, trace=_traced(),
                            args=[plain(each) for each in arguments])
    finally:
        del asker


# ------------------------------------------------------------------ the test's trace of SQLite

def _traced() -> bool:
    """A test has replaced `sqlite3.connect` (mock.patch patches the package's name, never `dbapi2`'s)."""
    return sqlite3.connect is not sqlite3.dbapi2.connect


def _replay(opened) -> None:
    """Each connection car-adv's SQLite opened, opened again through the test's `sqlite3.connect`, and each statement
    it ran run again on it, read-only - what the test's trace callback is shown of Rust's reads."""
    for each in opened or ():
        uri = Path(each["file"]).as_uri() + ("?mode=ro" if each["readonly"] else "")
        try:
            db = sqlite3.connect(uri, uri=True)
        except Exception:      # noqa: BLE001 - the test's connect refusing is the test's own answer
            continue
        try:
            for statement in each["statements"]:
                try:
                    db.execute(statement).fetchall()
                except sqlite3.Error:
                    pass
        finally:
            db.close()


def _answered(found):
    """A reply that carries SQLite's record (a traced call): replayed, then its value."""
    if isinstance(found, dict) and "__p5e_traced__" in found:
        _replay(found["__p5e_traced__"])
        return found["value"]
    return found


# ------------------------------------------------------------------ report.records

def _view_seam(paths, view):
    def seam(_line):
        if view is not None:
            return {"view": view()}
        # `watcher_view(paths)`: core's reader of the watcher's report (S3.3's seam), as the reference calls it
        from codex_auto_resume.ownreport import reading
        return {"view": reading.watcher_view(paths)}
    return seam


def records_read(paths, codex_home, codex_version=None, *, now=None, view=None) -> dict:
    journal = _module("state.journal")
    now = time.time() if now is None else now
    found = _call("records.read", str(paths.home), str(codex_home), codex_version, now,
                  [journal.EVENT_MAX_AGE, journal.EVENT_LIMIT], view=_view_seam(paths, view))
    return _answered(found)


# ------------------------------------------------------------------ report.document

def _facts():
    def version(_line):
        from codex_auto_resume import config
        return config.version()

    def windows(_line):
        return _reference("report.document", "windows_version")()
    return {"version": version, "windows": windows}


def _max_bytes():
    return _module("report.document").MAX_BYTES


def document_check_login(login) -> str:
    return _call("document.check_login", login)


def document_assemble(body, login, *, product_version=None, windows=None, now=None) -> dict:
    now = time.time() if now is None else now
    return _call("document.assemble", body, login, product_version, windows, now, _max_bytes(), **_facts())


def document_check(document) -> bytes:
    return _call("document.check", document, _max_bytes()).encode("ascii")


def document_encode(document) -> bytes:
    return _call("document.encode", document).encode("ascii")
