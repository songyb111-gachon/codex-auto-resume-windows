"""The pipe to `advserve` (car-adv's example, src/advanced/rust/crates/car-adv/examples/advserve/): one process per test
process, a JSON line each way, a session per object a test made (a `Runtime`, an `AdvancedState`).

A request goes out as `{"id", "call", "session", ...}`; while it waits, car-adv asks the test back (`{"ask": kind,
...}`): each question is answered here by the session's own object (`Session.answer`) - which may call car-adv again,
nested, before its answer is written (a code that reads its `Scoped`, an errand that sends). The reply `{"id",
"reply"}` ends the wait: its value, or a raise re-raised as the reference's own class (`Session.raised`).

Values cross as JSON: an enum as its value, a tuple or a set as a list, a dict whose keys are not all text as
`{"__pairs__": [[key, value], ...]}`, bytes as a list of numbers (car-adv `state::calls`'s rule, the advstore runner's).
"""
from __future__ import annotations

import enum
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import threading
import weakref

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
# The harness's own process start, taken as this module loads (seat proxy4a2): a test that patches `subprocess.Popen`
# to prove the product starts no process (test_package_engine_bound's `no_process`) patches the product's, never the
# start of the proxy's own advserve - which the reference lane does not have.
_POPEN = subprocess.Popen
ROOT = Path(__file__).resolve().parents[3]
WORKSPACE = ROOT / "src" / "advanced" / "rust"


def executable() -> Path:
    """CODEX_AR_ADVSERVE_EXE, else the advanced workspace's release build, else its debug build."""
    named = os.environ.get("CODEX_AR_ADVSERVE_EXE")
    if named:
        return Path(named)
    target = Path(os.environ.get("CARGO_TARGET_DIR") or WORKSPACE / "target")
    release = target / "release" / "examples" / "advserve.exe"
    debug = target / "debug" / "examples" / "advserve.exe"
    if not release.is_file() and debug.is_file():
        return debug
    return release


def plain(value):
    """A Python value as car-adv reads it."""
    if value is None or isinstance(value, (bool, int, float, str)):
        if isinstance(value, enum.Enum):
            return value.value
        return value
    if isinstance(value, enum.Enum):
        return plain(value.value)
    if isinstance(value, (bytes, bytearray)):
        return list(value)
    if isinstance(value, sqlite3.Row):
        value = dict(value)
    if isinstance(value, dict):
        if all(isinstance(name, str) for name in value):
            return {(name.value if isinstance(name, enum.Enum) else name): plain(item) for name, item in value.items()}
        return {"__pairs__": [[plain(name), plain(item)] for name, item in value.items()]}
    if isinstance(value, (list, tuple)):
        return [plain(item) for item in value]
    if isinstance(value, (set, frozenset)):
        return sorted((plain(item) for item in value), key=lambda item: (str(type(item)), repr(item)))
    if isinstance(value, Path):
        return str(value)
    if hasattr(value, "__dataclass_fields__"):
        return {name: plain(getattr(value, name)) for name in value.__dataclass_fields__}
    return repr(value)


def _floats_out(value):
    """JSON has no NaN or infinity: one crosses as `{"__float__": "nan" | "inf" | "-inf"}` (advserve's wire.rs)."""
    if isinstance(value, float) and value != value:
        return {"__float__": "nan"}
    if isinstance(value, float) and value in (float("inf"), float("-inf")):
        return {"__float__": "inf" if value > 0 else "-inf"}
    if isinstance(value, dict):
        return {key: _floats_out(item) for key, item in value.items()}
    if isinstance(value, (list, tuple)):
        return [_floats_out(item) for item in value]
    return value


def _float_in(found):
    if len(found) == 1 and found.get("__float__") in ("nan", "inf", "-inf"):
        return float(found["__float__"])
    return found


class Exited(RuntimeError):
    """advserve ended while a call was waiting for it."""


class Pipe:
    """The one `advserve` of this process. One lock, re-entered by the thread that holds it (a nested call); a session
    let go is closed at the next request, never from the collector's thread."""

    def __init__(self):
        self.lock, self.process, self.next_session, self.next_id, self.depth = threading.RLock(), None, 0, 0, 0
        self.sessions = weakref.WeakValueDictionary()
        self.gone = []
        self.last = {}
        # seat proxy5f3: who may write and read now (proxy5f3_floor.py) - a second thread nests while a world ask waits
        self.floor = __import__(__spec__.parent + ".proxy5f3_floor", fromlist=["x"]).Floor()
        # Every call made, by its kind: what the ledger reads to tell a file that reached car-adv from one that did not
        # (CODEX_AR_ADVPROXY_COUNT names a file each process appends its counts to as it ends).
        self.counts = {}
        self.warmed = False

    def warm(self):
        """advserve started, and a request of nothing answered, as the edition's package loads - before any test runs
        (seat proxy5b3). Its start is the proxy's, which the reference lane does not have: started at a test's first
        call, it was timed by that test - 1.6 to 3.7 s under other seats' builds, where a test bounds a send of the
        courier by 3 s (test_advanced_courier_mail_time's first test, mail_tls_time's QUIT one). Not counted as a call;
        an advserve that is not built or will not start is left to the first call to say."""
        if self.warmed:
            return
        self.warmed = True
        try:
            with self.lock:
                self.next_id += 1
                self.write({"id": self.next_id, "call": "close", "session": 0, "sessions": []})
                self.pump()
        except (Exited, OSError, ValueError):
            pass

    def start(self):
        if self.process is None or self.process.poll() is not None:
            path = executable()
            if not path.is_file():
                raise Exited("advserve is not built: cargo build --release -p car-adv --example advserve "
                             "(in src/advanced/rust)")
            # CODEX_AR_ADVSERVE_STDERR: a file advserve's own stderr is appended to (a seat's trace), else none
            trace = os.environ.get("CODEX_AR_ADVSERVE_STDERR")
            errors = open(trace, "ab") if trace else subprocess.DEVNULL
            self.process = _POPEN([str(path)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=errors, creationflags=NO_WINDOW, cwd=str(ROOT))
        return self.process

    def session(self, owner) -> int:
        with self.lock:
            self.next_session += 1
            self.sessions[self.next_session] = owner
            weakref.finalize(owner, self.gone.append, self.next_session)
            return self.next_session

    def write(self, message):
        process = self.start()
        process.stdin.write((json.dumps(_floats_out(message), ensure_ascii=True) + "\n").encode("utf-8"))
        process.stdin.flush()

    def read(self):
        line = self.process.stdout.readline()
        if not line:
            raise Exited("advserve ended (exit %s)" % self.process.poll())
        return json.loads(line, object_hook=_float_in)

    def request(self, session: int, call: str, **fields):
        """`call` for `session`: its value, or the reference's own raise."""
        with self.floor.request():
            self.depth += 1
            try:
                if self.depth == 1 and self.gone:
                    closing, self.gone[:] = list(self.gone), []
                    self.next_id += 1
                    self.write({"id": self.next_id, "call": "close", "session": 0, "sessions": closing})
                    self.pump()
                self.next_id += 1
                self.counts[call] = self.counts.get(call, 0) + 1
                patched = build()
                if patched is not None:
                    fields = dict(fields, build=patched)
                hooks = patched_hooks()
                if hooks:
                    fields = dict(fields, patched=hooks)
                called = __import__(__spec__.parent + ".proxy5f_codes", fromlist=["x"]).called_hooks()   # seat proxy5f
                if called:
                    fields = dict(fields, called=called)
                fields = __import__(__spec__.parent + ".proxy4b2_faults", fromlist=["x"]).with_class_faults(fields)
                fields = __import__(__spec__.parent + ".proxy5f3_state", fromlist=["x"]).with_replaced(fields)   # proxy5f3
                # seat proxy5a: the module values a test sets that car-adv reads (codex.headless' timing and
                # EMPTY_REFUSED), on every request; what car-adv set of them is put back from the reply
                synced = __import__(__spec__.parent + ".proxy5a_headless", fromlist=["x"])
                fields = synced.with_module_values(fields, self.depth)
                # seat proxy5h: the code methods a test replaced on their reference class (proxy5h_state.py)
                fields = __import__(__spec__.parent + ".proxy5h_state", fromlist=["x"]).with_methods(fields)
                fields = dict(fields, l10n_environ=__import__(__spec__.parent + ".proxy5j2_locale",           # seat proxy5j2
                                                              fromlist=["x"]).l10n_environ())
                self.write(dict(fields, id=self.next_id, call=call, session=session))
                reply = self.pump()
                synced.from_reply(self.last)
            finally:
                self.depth -= 1
        if "raised" in reply:
            owner = self.sessions.get(session)
            raise (owner.raised(reply) if owner is not None else RuntimeError(reply.get("raised")))
        return reply.get("ok")

    def pump(self):
        """Read until this request's reply, answering every question asked meanwhile."""
        while True:
            line = self.read()
            if "reply" in line:
                self.last = line
                return line["reply"]
            owner = self.sessions.get(line.get("session"))
            try:
                if owner is None:
                    raise RuntimeError("no such session")
                with self.floor.answering(_opens_the_floor(line)):
                    answer = {"answer": owner.answer(line)}
            except BaseException as error:     # noqa: BLE001 - every raise is the test's answer, said by class
                answer = raised_answer(error)
            self.write(answer)


# The asks whose answer leaves the floor open (proxy5f3_floor.py `answering`): a world ask - a function of the test's own
# that may wait on another thread (seat proxy5f3) - and seat proxy5c's asks, whose answer may wait for a thread of the
# test's own that calls car-adv meanwhile (a probe of the saved accounts' lock started from a session_for, another
# switch started from a restart's hands: `p5c`, and the MALR restart's `p4b2`). proxy5c let the whole pipe go for every
# ask; Integration 15 part 2 keeps that through the floor, which also holds each answer until its request is the
# innermost again. An answer made on proxy5b4's pump thread (`advproxy-beside`: the asks of car-adv's own server and
# poll threads) never opens it: opened there, the test's own requests ran between that ask and its answer, and
# test_advanced_telegram's resident lost its poller (its follow read False).
OPENING_ASKS = ("world", "p5c", "p4b2")


def _opens_the_floor(line) -> bool:
    return line.get("ask") in OPENING_ASKS and threading.current_thread().name != "advproxy-beside"


# The opening's statements a test may patch in `state.session` to cut a run short (car-adv `state::builds`).
BUILD_STATEMENTS = ("UPGRADE_TO_V019", "FREE_OPTIONS", "FREE_WORDINGS", "MARKED")


def build():
    """"A build of version N": while a test has the reference's `session.SCHEMA_VERSION`, `session.TABLES` or one of
    the opening's statements patched, what car-adv's `state::builds` holds the file to for the call - else None."""
    import sys
    session = sys.modules.get("codex_auto_resume_advanced.state.session")
    schema = sys.modules.get("codex_auto_resume_advanced.state.schema")
    if session is None or schema is None:
        return None
    version, tables = getattr(session, "SCHEMA_VERSION", None), getattr(session, "TABLES", None)
    statements = {name: getattr(session, name) for name in BUILD_STATEMENTS
                  if getattr(session, name, None) is not getattr(schema, name, None)}
    if version == schema.SCHEMA_VERSION and tables is schema.TABLES and not statements:
        return None
    named = next((name for name in sorted(vars(schema)) if name.startswith("TABLES") and getattr(schema, name) is tables),
                 None)
    return {"version": version, "tables": named or "TABLES",
            "statements": {name: [each] if isinstance(each, str) else list(each) for name, each in statements.items()}}


# The hooks a shipped code can be asked at (car-adv's `Code`), the names a test patches on the reference's class.
HOOK_NAMES = frozenset(("records", "gate", "text", "sender", "outcome", "schedule", "tick", "start_route",
                        "partition", "supervise", "delivery", "unloaded", "admission", "sessions", "eligibility",
                        "notice", "power", "resident", "bind", "rule_for", "taken", "carries", "not_taken", "holds",
                        "watched_due", "words_sent", "acted_when_told", "tend", "images_of"))
_CLASSES = []


def _code_classes():
    """(capability, the reference's class of its code) of every shipped definition: the class its `make` says it
    makes (its return annotation, read in its own module - nothing is made)."""
    if _CLASSES:
        return _CLASSES
    import sys
    registry = sys.modules.get("codex_auto_resume_advanced.registry")
    if registry is None:
        return []
    found = []
    for definition in registry.REGISTRY:
        make = definition.make
        module = sys.modules.get(getattr(make, "__module__", "") or "")
        named = getattr(make, "__annotations__", {}).get("return")
        made = getattr(module, named, None) if isinstance(named, str) else named
        if isinstance(made, type):
            found.append((definition.id, made))
    _CLASSES.extend(found)
    return _CLASSES


def patched_hooks() -> list:
    """[capability, hook, class it raises] of each hook a test has patched with a raise on a shipped code's reference
    class (`patch.object(StartWithCodex, "start_route", side_effect=RuntimeError(...))`): car-adv's code of that
    capability raises it there while the patch stands (advserve hooked.rs)."""
    found = []
    for capability, made in _code_classes():
        for name, value in vars(made).items():
            if name not in HOOK_NAMES or not hasattr(value, "side_effect") or callable(getattr(value, "__func__", None)):
                continue
            effect = value.side_effect
            if isinstance(effect, BaseException):
                found.append([capability, name, type(effect).__name__])
            elif isinstance(effect, type) and issubclass(effect, BaseException):
                found.append([capability, name, effect.__name__])
    # seat proxy5a2: a hook patched with a function of the test's own, asked of it (proxy5a2_hooked.py)
    found.extend(__import__(__spec__.parent + ".proxy5a2_hooked", fromlist=["x"]).function_hooks())
    return found


def raised_answer(error) -> dict:
    """What a hook (or a source) raised, as car-adv's `Raised`: the class, the class it came from, and the advanced
    edition's frames it passed (`runtime._said_raised`'s words)."""
    import traceback
    cause = getattr(error, "__cause__", None) or getattr(error, "__context__", None)
    said = ""
    try:
        import codex_auto_resume_advanced
        package = os.path.normcase(os.path.dirname(os.path.abspath(codex_auto_resume_advanced.__file__))) + os.sep
        frames = [frame for frame in traceback.extract_tb(error.__traceback__)
                  if os.path.normcase(os.path.abspath(frame.filename)).startswith(package)]
        said = " < ".join("%s:%s %s" % (os.path.basename(frame.filename), frame.lineno, frame.name)
                          for frame in reversed(frames[-6:]))
    except Exception:
        pass
    return {"raise": type(error).__name__, "cause": type(cause).__name__ if cause is not None else None,
            "at": said or None}


PIPE = Pipe()


def _say_counts():
    named = os.environ.get("CODEX_AR_ADVPROXY_COUNT")
    if named and PIPE.counts:
        with open(named, "a", encoding="utf-8") as out:
            out.write(json.dumps({"pid": os.getpid(), "counts": PIPE.counts}) + "\n")


import atexit  # noqa: E402
atexit.register(_say_counts)
