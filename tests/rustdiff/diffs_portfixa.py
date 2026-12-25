"""Seat portfixa: the port differences REVIEW-adv and the audit left open in car-adv and car-engine, each held to the
v0.6.26 tag by the same scenario on both sides (outputs/plans/v0627-rust/REVIEW-adv.md F1-F3, N1, N3, N4; AUDIT-v0628
:178, :224).

The reference runs under the tag's own advanced edition (`advref.run`, on the bundled 3.14.10), the Rust side is car-adv's
example `advportfix` (src/advanced/rust/crates/car-adv/examples/advportfix); every home is a scratch folder, no window is
shown, and nothing reaches the network but a test's own loopback.

    python -X utf8 tests/rustdiff/run.py --build --reference v0.6.26 --reference-python bundled -k PortFixA
"""
from __future__ import annotations

import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from rustdiff import advref, advreport, intended

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
EXAMPLE = "advportfix"


def rust(cases: list) -> list:
    """`advportfix`'s answers to `cases` ([op, arg, ...] each)."""
    exe = advreport.binary(EXAMPLE)
    if not exe.is_file():
        advreport.build(EXAMPLE)
    done = subprocess.run([str(exe)], input=json.dumps({"cases": cases}).encode("utf-8"), capture_output=True,
                          creationflags=NO_WINDOW, timeout=900)
    if done.returncode != 0:
        raise AssertionError("advportfix failed (%d): %s" % (done.returncode, done.stderr[-3000:].decode("utf-8", "replace")))
    return json.loads(done.stdout.decode("utf-8"))["results"]


def reference(script: str, *arguments) -> dict:
    """The tag's answer: the script prints one JSON value."""
    done = advref.run(script, *arguments)
    if done.returncode != 0:
        raise AssertionError("the reference failed (%d): %s" % (done.returncode, done.stderr[-3000:].decode("utf-8", "replace")))
    return json.loads(done.stdout.decode("utf-8"))


GIL = r'''
import json, sys, threading, time, sqlite3
from pathlib import Path
from codex_auto_resume import config
from codex_auto_resume.domain.plug import DEFER, Surface
from codex_auto_resume_advanced import policy
from codex_auto_resume_advanced.plug import AdvancedPlug
from codex_auto_resume_advanced.registry import REGISTRY

NOW = 1800000000.0
home = Path(sys.argv[1])
plug = AdvancedPlug(config.Paths(home), registry=REGISTRY, clock=lambda: NOW, policy=lambda: policy.NONE,
                    view=lambda: {}, measured=lambda: {})
def said(value):
    if value is DEFER:
        return "DEFER"
    return str(value) if hasattr(value, "value") else value
def ceiling(hourly, generation):
    return {"command": "advanced-ceiling", "argument": {"global_hourly": hourly, "generation": generation}}
def surface(facts):
    try:
        return said(plug.surface(Surface.BRIDGE, facts))
    except Exception:
        return "raised"
made = surface(ceiling(5, plug.runtime.state.meta()["generation"]))
core = sqlite3.connect(home / "core.sqlite", timeout=10, isolation_level=None, check_same_thread=False)
attached = plug.runtime.state.attach(core)
core.execute("BEGIN IMMEDIATE")
following = plug.runtime.state.meta()["generation"]
out = {}
writer = threading.Thread(target=lambda: out.update(write=surface(ceiling(4, following))))
writer.start()
time.sleep(0.3)
record = {"interruption_id": "a" * 64, "thread_id": "0a1b2c3d-0001-7000-8000-000000000001", "state": "waiting",
          "category": "usage_limit"}
started = time.monotonic()
try:
    claimed = said(plug.claim_ledger(core, record, NOW, frozenset()))
except Exception:
    claimed = "raised"
waited = time.monotonic() - started
core.execute("COMMIT")
writer.join()
after = plug.runtime.state.meta()["global_hourly"]
plug.runtime.state.close()
core.close()
print(json.dumps({"made": made, "attached": bool(attached), "claim": claimed,
                  "claim_came": "at once" if waited < 2 else "late", "write": out["write"], "global_hourly": after}))
'''


class PortFixAGilDiff(unittest.TestCase):
    """a1 (REVIEW-adv F1): a claim through the plug while another thread's plug call waits on SQLite for that claim."""

    def test_the_claim_goes_on_while_the_other_write_waits(self):
        with tempfile.TemporaryDirectory(prefix="portfixa-gil-") as scratch:
            theirs, mine = Path(scratch) / "reference", Path(scratch) / "rust"
            theirs.mkdir()
            mine.mkdir()
            expected = reference(GIL, str(theirs))
            [actual] = rust([["gil", str(mine)]])
        self.assertEqual(actual, {"ok": expected})
        self.assertEqual(expected["claim_came"], "at once")
        self.assertEqual(expected["write"].get("generation"), 2)


# ------------------------------------------------------------------------------------------ a2: one bound, exit and output
# A child that exits at once while one it started holds the pipes for HOLD seconds (cmd /c start /b PING): the tag's
# `communicate(timeout=)` bounds the output's end too. PING asks loopback only.
HOLD = 8


def system32(name: str) -> str:
    import os
    return str(Path(os.environ["SystemRoot"]) / "System32" / name)


def held(seconds: int = HOLD) -> list:
    return [system32("cmd.exe"), "/c", "start", "/b", system32("PING.EXE"), "-n", str(seconds + 1), "127.0.0.1"]


def gh_cases() -> list:
    """[argv, stdin (text or None), timeout, (the seconds that part the answer's time classes)]."""
    return [
        [[system32("cmd.exe"), "/c", "echo", "answered"], None, 5, [3]],
        [[system32("cmd.exe"), "/c", "exit", "3"], None, 5, [3]],
        [[system32("cmd.exe"), "/c", "exit", "-1"], None, 5, [3]],      # returncode: Windows' unsigned 4294967295
        [[system32("cmd.exe"), "/c", "more"], "from stdin\r\n", 5, [3]],
        [[system32("PING.EXE"), "-n", "6", "127.0.0.1"], None, 2, [3.5]],
        [held(), None, 3, [5.5]],
    ]


def came(seconds: float, parts: list) -> int:
    return sum(seconds >= part for part in parts)


GH = r'''
import json, os, sys, time
from codex_auto_resume_advanced.report import github
cases = json.loads(sys.argv[1])
found = []
for argv, stdin, timeout, parts in cases:
    started = time.monotonic()
    try:
        code, out, err = github.run_process(argv, env=dict(os.environ), cwd=os.environ["SystemRoot"],
                                            stdin=None if stdin is None else stdin.encode("utf-8"), timeout=timeout)
        answer = {"code": code, "out": out, "err": err}
    except Exception as exc:
        answer = {"raised": type(exc).__name__}
    answer["came"] = sum(time.monotonic() - started >= part for part in parts)
    found.append(answer)
print(json.dumps(found))
'''

FINISH = r'''
import json, subprocess, sys, time
from codex_auto_resume_advanced.engine import anchor
cases = json.loads(sys.argv[1])
found = []
for argv, timeout, parts in cases:
    started = time.monotonic()
    process = subprocess.Popen(argv, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                               creationflags=subprocess.CREATE_NO_WINDOW)
    answer = anchor.finish_request(process, timeout=timeout)
    answer["came"] = sum(time.monotonic() - started >= part for part in parts)
    found.append(answer)
print(json.dumps(found))
'''


def finish_cases() -> list:
    """[argv, timeout, parts]: what finish_request answers, and when."""
    return [
        [[system32("cmd.exe"), "/c", "echo", "tokens"], 5, [3]],
        [[system32("PING.EXE"), "-n", "6", "127.0.0.1"], 2, [3.5]],
        [held(), 2, [5.5]],
    ]


class PortFixAGhDiff(unittest.TestCase):
    """a2 (REVIEW-adv F3): the gh runner's one time limit covers gh's output as well as its exit."""

    def test_the_runner_answers_as_communicate(self):
        cases = gh_cases()
        expected = reference(GH, json.dumps(cases))
        actual = rust([["gh", case] for case in cases])
        for case, want, got in zip(cases[:-1], expected, actual):
            self.assertEqual(got, {"ok": want}, case)
        # The last, whose child holds the pipes past the limit: both end it as timed out, and where the tag then waits for
        # that child's end, however long, Rust answers at the limit (v0.6.29).
        intended.held(self, "gh whose child holds its pipes past the limit", expected[-1], actual[-1]["ok"])
        self.assertEqual(expected[-1]["raised"], "GhTimeout")


class PortFixAFinishDiff(unittest.TestCase):
    """a2: the anchor's request (and the weekly check, which shares `communicate`) bounded the same way."""

    def test_finish_request_answers_as_communicate(self):
        cases = finish_cases()
        expected = reference(FINISH, json.dumps(cases))
        actual = rust([["finish", case] for case in cases])
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, {"ok": want}, case)
        self.assertEqual(expected[-1]["end"], "timed_out")


# --------------------------------------------------------------- seat advgil (AUDIT-LEFT W2): two hooks' waits beside
# The tag's runtime has no lock but the GIL, which `communicate` lets go: two capabilities' hooks, each waiting on its
# request on a thread of its own, wait beside each other. car-adv's runtime holds its Gil around every hook; its child,
# pipe and network waits let it go (`outside_the_gil`), so the two waits overlap there too.
BESIDE = r'''
import json, subprocess, sys, threading, time
from codex_auto_resume_advanced.engine import anchor
argv, count, timeout, parts = json.loads(sys.argv[1])
answers = [None] * count
def one(at):
    process = subprocess.Popen(argv, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                               creationflags=subprocess.CREATE_NO_WINDOW)
    answers[at] = anchor.finish_request(process, timeout=timeout)["end"]
started = time.monotonic()
threads = [threading.Thread(target=one, args=(at,)) for at in range(count)]
for thread in threads:
    thread.start()
for thread in threads:
    thread.join()
print(json.dumps({"ends": answers, "came": sum(time.monotonic() - started >= part for part in parts)}))
'''


class PortFixABesideDiff(unittest.TestCase):
    """Seat advgil (row 394): two requests of 2 s each, waited for by two hooks of one runtime at once, end together
    (came 0: under 3.5 s in all); one after the other would be 4 s (came 1)."""

    def test_two_hooks_wait_beside_each_other(self):
        case = [[system32("PING.EXE"), "-n", "3", "127.0.0.1"], 2, 10, [3.5]]
        expected = reference(BESIDE, json.dumps(case))
        [actual] = rust([["beside", case]])
        self.assertEqual(actual, {"ok": expected})
        self.assertEqual(expected, {"ends": ["exited", "exited"], "came": 0})

# --------------------------------------------------------------------------------- a3: a creating open's OSError
ENSURE = r'''
import json, sys
from pathlib import Path
from codex_auto_resume import config
from codex_auto_resume_advanced.state import AdvancedState, StateError
from codex_auto_resume_advanced.registry import REGISTRY
found = []
for home, blocked in json.loads(sys.argv[1]):
    home = Path(home)
    home.mkdir(parents=True, exist_ok=True)
    if blocked:
        (home / blocked).parent.mkdir(parents=True, exist_ok=True)
        (home / blocked).write_bytes(b"")
    state = AdvancedState(config.Paths(home), registry=REGISTRY, clock=lambda: 1800000000.0)
    try:
        found.append({"written": state.set_global_hourly(5, generation=0, actor="dashboard")})
    except Exception as exc:
        found.append({"raised": type(exc).__name__, "state": isinstance(exc, StateError), "said": str(exc)})
    finally:
        state.close()
print(json.dumps(found))
'''


class PortFixAEnsureDiff(unittest.TestCase):
    """a3 (REVIEW-adv N1, AUDIT :178): `Paths.ensure()`'s OSError on a creating open is the state's own refusal,
    StateError("cannot open the advanced state"), as `_opened`'s `except (OSError, sqlite3.Error)` makes it."""

    def test_an_oserror_of_ensure_is_a_state_error(self):
        blocks = [None, "logs", "config", "config/advanced"]   # the last: ensure() passes, the folder's mkdir fails
        with tempfile.TemporaryDirectory(prefix="portfixa-ensure-") as scratch:
            expected = reference(ENSURE, json.dumps([[str(Path(scratch) / ("reference-%d" % index)), block]
                                                     for index, block in enumerate(blocks)]))
            actual = rust([["ensure", str(Path(scratch) / ("rust-%d" % index)), block]
                           for index, block in enumerate(blocks)])
        self.assertEqual(actual, [{"ok": each} for each in expected])
        self.assertEqual(expected[1], {"raised": "StateError", "state": True, "said": "cannot open the advanced state"})


# ------------------------------------------------------------------------------------- a4: the courier's own name
LAN = r'''
import json
from codex_auto_resume_advanced.courier import api
print(json.dumps(api.lan_addresses()))
'''


class PortFixALanDiff(unittest.TestCase):
    """a4 (REVIEW-adv N3): `lan_addresses` resolves `socket.gethostname()` - the DNS host name - with or without
    %COMPUTERNAME% in the environment (the courier starts with its parent's). No request leaves the PC."""

    def test_the_addresses_are_the_host_names(self):
        import os
        expected = reference(LAN)
        for environment in (dict(os.environ), {k: v for k, v in os.environ.items() if k.upper() != "COMPUTERNAME"}):
            exe = advreport.binary(EXAMPLE)
            if not exe.is_file():
                advreport.build(EXAMPLE)
            done = subprocess.run([str(exe)], input=json.dumps({"cases": [["lan"]]}).encode("utf-8"),
                                  capture_output=True, env=environment, creationflags=NO_WINDOW, timeout=300)
            self.assertEqual(done.returncode, 0, done.stderr[-2000:])
            self.assertEqual(json.loads(done.stdout.decode("utf-8"))["results"], [{"ok": expected}],
                             "COMPUTERNAME %s" % ("set" if "COMPUTERNAME" in environment else "absent"))


# --------------------------------------------------- seat advhost (AUDIT-LEFT W3): a computer name that is not ASCII
# `socket.getaddrinfo` hands Windows a str host encoded with the `idna` codec (socketmodule.c's
# PyUnicode_AsEncodedString(host, "idna")). The codec itself is held to car-adv's `courier::idna::encode` over every
# code point alone and a seeded corpus of mixed labels; `lan_addresses` with `socket.gethostname` patched and
# `socket.getaddrinfo` standing in for the system's lookup - it encodes as the C code does and answers fixed addresses,
# so nothing is resolved and no request leaves the PC.
IDNA = r'''
import json, sys
found = []
for name in json.loads(sys.stdin.read()):
    try:
        found.append(name.encode("idna").decode("ascii"))
    except UnicodeError:
        found.append(None)
print(json.dumps(found))
'''

LAN_NAMED = r'''
import json, socket, sys
from codex_auto_resume_advanced.courier import api
names, canned = json.loads(sys.argv[1])
found = []
for name in names:
    asked = []
    def lookup(host, port, family=0, *rest, **named):
        encoded = host.encode("idna") if isinstance(host, str) else host
        asked.append(encoded.decode("ascii"))
        return [(socket.AF_INET, socket.SOCK_STREAM, 0, "", (each, 0)) for each in canned]
    socket.gethostname = lambda: name
    socket.getaddrinfo = lookup
    found.append({"addresses": api.lan_addresses(), "asked": asked})
print(json.dumps(found))
'''

# Every kind of character nameprep treats apart: ASCII, the dots, B.1 (mapped to nothing), case and compatibility
# mappings, combining marks of several classes (reordered, composed or blocked), Hangul syllables and jamo, scripts
# right to left, prohibited characters, a sharp s, the ACE prefix's letters, and characters Unicode 3.2 did not have.
POOL = ("aAzZ09-xn" + ".。．｡" + "­​‍️" + "ßİΣςẞÅΩ"
        + "ﬁ㎒①Ａ½" + "ȩְཱི̣́̀̂̈ͅ"
        + "éÅẠ각가한국ㄱ"
        + "אבال١‏" + "　 ￹⿰\U000e0001" + "例テ\U0001f600͸")


def idna_corpus() -> list:
    import random
    picked = random.Random(396)
    names = [chr(point) for point in range(0x110000) if not 0xD800 <= point < 0xE000]
    names += ["".join(picked.choice(POOL) for _ in range(picked.randint(1, 8))) for _ in range(30000)]
    names += ["a" * 63, "a" * 64, "한" * 20, "ß" * 40, "ß" * 31 + "x", "xn--ü", "a..b", "한..x"]
    return names


class PortFixAIdnaDiff(unittest.TestCase):
    """Seat advhost (row 396): `courier::idna::encode` answers what the tag's Python's `name.encode("idna")` does - the
    encoded name, or None where the codec raises - for every code point and 30,000 seeded mixed names."""

    def test_every_name_encodes_as_the_codec_does(self):
        names = idna_corpus()
        done = advref.run(IDNA, stdin=json.dumps(names).encode("utf-8"))
        self.assertEqual(done.returncode, 0, done.stderr[-2000:])
        expected = json.loads(done.stdout.decode("utf-8"))
        [actual] = rust([["idna", names]])
        self.assertIn("ok", actual)
        wrong = [(name, want, got) for name, want, got in zip(names, expected, actual["ok"]) if want != got]
        self.assertEqual(wrong[:20], [], "%d of %d differ" % (len(wrong), len(names)))
        self.assertEqual(len(actual["ok"]), len(names))

    def test_the_nameprep_tables_are_the_reference_pythons(self):
        import sys
        done = subprocess.run([sys.executable, "-X", "utf8", str(Path(__file__).with_name("gen_nameprep.py")), "--check"],
                              capture_output=True, encoding="utf-8", errors="replace", creationflags=NO_WINDOW,
                              timeout=900)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)


class PortFixALanNamedDiff(unittest.TestCase):
    """Seat advhost (row 396): `lan_addresses` with the host name given and the lookup standing in: the name Windows is
    asked for and the addresses kept are the tag's, and a name the codec refuses is never looked up."""

    def test_the_lookup_is_asked_for_the_encoded_name(self):
        names = ["ExampleUser-PC", "한국-PC", "straße", "ＥＸＡＭＰＬＥ",
                 "例え.テスト.", "한..국", "ß" * 40, "a" * 64, "aمثال"]
        canned = ["10.0.0.5", "127.0.0.1", "169.254.1.1", "10.0.0.5", "0.0.0.0", "224.0.0.1", "192.168.1.2",
                  "172.16.0.9", "10.1.1.1", "10.2.2.2"]
        expected = reference(LAN_NAMED, json.dumps([names, canned]))
        [actual] = rust([["lan_named", names, canned]])
        self.assertEqual(actual, {"ok": expected})
        self.assertEqual(expected[1], {"addresses": ["10.0.0.5", "192.168.1.2", "172.16.0.9", "10.1.1.1"],
                                       "asked": ["xn---pc-lt8lk11n"]})


# ------------------------------------------------------------------------------- a5: the real transport's sends pool
from rustdiff.appserverdiff import AppBase, Fake, facts, op  # noqa: E402

POOL_THREAD = "0a1b2c3d-0001-7000-8000-00000000000a"
POOL_HELP = "Usage: codex queue [OPTIONS]\n\n  --thread <ID>     the conversation\n  --message <TEXT>  what to send\n"


class PortFixAPoolDiff(AppBase):
    """a5 (AUDIT :224): the reference's P12 pool sends through core's own backend from its workers (`_pooled`: `sender is
    self.backend`), each receipt waited for beside the others'; car-engine's real Transport hands that send
    (`worker_send`) and waits for receipts the same way. Two and three sends at once, each `codex queue` 2 s long."""

    def test_sends_wait_beside_each_other(self):
        known = facts()
        made = []
        for count in (2, 3):
            root = self.scratch / ("pool-%d" % count)
            root.mkdir()
            root = root.resolve()
            local, home = root / "local", root / "codex-home"
            home.mkdir(parents=True)
            fake = Fake(local, {
                "version": {"stdout": "codex-cli 0.171.0\n", "code": 0}, "help": {"stdout": POOL_HELP, "code": 0},
                "queue": {"stdout": "Queued message 0a1b2c3d-0001-7000-8000-0000000000ff for thread {thread}.\n",
                          "code": 0, "sleep": 2},
                "server": {"answers": {}}})
            env = {"LOCALAPPDATA": str(local), "ProgramW6432": r"C:\Program Files", "USERPROFILE": str(root / "profile")}
            made.append({"world": {"env": env, "pid": 4242, "clock": 2000.0},
                         "ops": [op("backend.new", str(home), str(fake.exe), False, known["version"], known["bundled"]),
                                 op("backend.compatible"),
                                 op("backend.sends_beside", POOL_THREAD, "keep going", count, 3.5)]})
        self.script(made, "pooled sends")
        expected = self.reference_answers(made)
        self.assertTrue(all(case["results"][-1]["ok"]["beside"] for case in expected), expected)
