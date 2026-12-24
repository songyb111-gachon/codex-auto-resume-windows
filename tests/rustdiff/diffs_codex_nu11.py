"""Seat nud (v0.6.27 beta.3; NU11-13-DESIGN 1.7, 2.3 and 3.4): the beta's behaviour changes of NU11 (the second send
route), held to v0.6.26 as the named intended differences of `intended.json`, and everything else held EQUAL.

The route is compiled OFF in the beta (`SECOND_ROUTE`, DECISIONS.md "NU11-NU13's design questions" Q2), so these cases turn
it on where they mean to (`backend.set {"second_route": true}`, car-harness; the reference ignores the key) and ask the
same questions of the same fake engines of both sides. A fake engine here is `car-fake-codex`: `queue --help` that offers
the flags or does not, `app-server generate-json-schema` that lists `thread/queue/add` (the advanced edition's own schema
fixture, `src/advanced/tests/data/autocheck_schema.json`) or does not, and an `app-server --stdio` that answers the add as
the case says. Nothing of this PC's Codex is read or started; the fake is the only process, with no window.

* RouteRuleDiff.test_the_route_rule - the table of 1.2 over `compatible()`, `engine_checks()` and the backend's state:
  help PASS (the schema is never asked: EQUAL), help that could not run (EQUAL), help FAIL by exit code or by the flags
  gone with a schema that lists the add and the delete (the route: `compatible()` Ok where v0.6.26 says
  `unsupported_codex_version`), and the same with a schema that does not (EQUAL: nothing is accepted); each with the
  route off (EQUAL: v0.6.26's answer, no schema child), and with data that marks the version incompatible.
* RouteSendDiff.test_every_answer_to_the_add - `send` on the route, every row of 1.3's table, every launch guard, every
  preflight refusal, and what the helper was sent byte for byte (the client id a fresh uuid4, shown as `<uuid4>`).
* RouteSendDiff.test_the_helper_reads_and_deletes - `usage()` and `delete_queue()` through the helper on the route.
* RouteReportDiff.test_the_report - the compatibility report and view of an engine on the route: the one added check,
  `exact_thread_recovery` COMPATIBLE, the overall word, and a report on a PASS engine byte for byte as before.
* RouteLogDiff.test_the_engine_sentences - the words the watcher's log and the command line say of an engine, with the
  route on and off, for every word the registry can give it.
* RouteOwnReportDiff.test_the_own_report_places_the_route_lines - the own report over logs whose engine lines are the
  route's sentences, and the tag's, and near ones.
* RouteAutocheckDiff.test_the_autocheck_and_discovery_on_the_route - the advanced edition's automatic check and core's
  discovery on an engine whose `queue --help` lost the flags.
* RouteMqrDiff.test_the_probe_is_listed - the one measurement and the one methods row `mqr` adds to the advanced
  vocabulary, apart from the Goal try's (GF5): seat nu11p's probe (the existing vocabulary and protocol diffs hold the
  whole lists, GF5's entries now allowing the id as well).
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import shutil

from rustdiff import advcodex, advdiff, advreport, intended
from rustdiff import diffs_advcodex_autocheck as diffs_autocheck
from rustdiff.advcodex import Engine
from rustdiff.appserverdiff import AppBase, Fake, facts, op, own_cwd

RECORD: list[str] = []
ROOT = Path(__file__).resolve().parents[2]
THREAD = "0a1b2c3d-0001-7000-8000-00000000000a"
QUEUED = "0a1b2c3d-0001-7000-8000-0000000000ff"
HELP = "Usage: codex queue [OPTIONS]\n\n  --thread <ID>     the conversation\n  --message <TEXT>  what to send\n"
GONE = "Usage: codex queue [OPTIONS]\n\n  --to <ID>         the conversation\n  --text <TEXT>     what to send\n"
VERSION = {"stdout": "codex-cli 0.171.0\n", "code": 0}
INIT = [{"result": {"codexHome": "{home}", "platformOs": "windows", "userAgent": "codex_cli_rs/0.171.0"}}]
USAGE = {"rateLimitsByLimitId": {"codex": {"primary": {"usedPercent": 40, "windowDurationMins": 300,
                                                       "resetsAt": 1764000000}, "rateLimitReachedType": None}}}
UUID4 = re.compile(r'("clientUserMessageId":\s*")[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}(")')
SCHEMA_FILE = ROOT / "src" / "advanced" / "tests" / "data" / "autocheck_schema.json"
ON = {"second_route": True}
OFF = {"second_route": False}


def schema_document(kind: str):
    """Codex's whole schema as the advanced fixture has it (it lists `thread/queue/add` with `threadId`, `input` and
    `clientUserMessageId`, and `thread/queue/delete`), with what `kind` takes away."""
    document = json.loads(SCHEMA_FILE.read_text(encoding="utf-8"))
    requests = document["definitions"]["ClientRequest"]["oneOf"]

    def named(entry):
        return entry["properties"]["method"]["enum"][0]
    if kind == "no_add":
        requests[:] = [each for each in requests if named(each) != "thread/queue/add"]
    elif kind == "no_delete":
        requests[:] = [each for each in requests if named(each) != "thread/queue/delete"]
    elif kind == "no_input":
        del document["definitions"]["v2"]["ThreadQueueAddParams"]["properties"]["input"]
    return document


def schema_entry(kind: str):
    """The fake engine's `schema` entry for `kind`: none (the command is not there), garbage, a refused `--experimental`
    form asked again plain, or the document."""
    if kind == "none":
        return None
    if kind == "garbage":
        return {"text": "{not json"}
    if kind == "plain_only":
        return {"code": 2, "plain": {"document": schema_document("pass")}}
    return {"document": schema_document(kind)}


def script(*, help_text=HELP, help_code=0, schema="none", answers=None, **parts):
    base = {"version": VERSION, "help": {"stdout": help_text, "code": help_code},
            "queue": {"stdout": "Queued message %s for thread {thread}.\n" % QUEUED, "code": 0},
            "server": {"answers": dict({"initialize": [INIT]}, **(answers or {}))}}
    entry = schema_entry(schema)
    if entry is not None:
        base["schema"] = entry
    base.update(parts)
    return base


def stamped(_operation, answer):
    """A file's stamp (its size and modification time, which the case's own files have afresh on each run) as
    `<stamp>`: what is compared is whether the backend holds one."""
    if isinstance(answer, dict):
        return {key: ("<stamp>" if key == "signature" and isinstance(value, list) else stamped(None, value))
                for key, value in answer.items()}
    if isinstance(answer, list):
        return [stamped(None, value) for value in answer]
    return answer


def bucket(seconds: float) -> str:
    return "none" if seconds < 3.8 else "end wait" if seconds < 15 else "call wait" if seconds < 40 else "longer"


def digests(answer, found=None) -> list:
    """Every `path_digest` an answer holds, in order (a hash of the engine's path, which each run places afresh)."""
    found = [] if found is None else found
    if isinstance(answer, dict):
        for key, value in answer.items():
            if key == "path_digest":
                found.append(value)
            else:
                digests(value, found)
    elif isinstance(answer, list):
        for value in answer:
            digests(value, found)
    return found


def undigested(answer):
    if isinstance(answer, dict):
        return {key: ("<path digest>" if key == "path_digest" else undigested(value)) for key, value in answer.items()}
    if isinstance(answer, list):
        return [undigested(value) for value in answer]
    return answer


def alike(theirs, mine):
    """The two answers with their path digests written `<path digest>` where both sides hold the same ones (the digest is
    of the same path on both; a side that differs keeps its own and fails)."""
    if digests(theirs) == digests(mine):
        return undigested(theirs), undigested(mine)
    return theirs, mine


def shown(operation, answer):
    """What is compared of one op's answer: stamps and the usage's wait as the wait it is."""
    answer = stamped(operation, answer)
    if operation["op"] == "backend.usage" and isinstance(answer.get("ok"), dict) and "seconds" in answer["ok"]:
        return {"ok": dict(answer["ok"], seconds=bucket(answer["ok"]["seconds"]))}
    return answer


def schema_children(taken: dict) -> int:
    """How many times the fake engine was started as `app-server generate-json-schema` (the route's schema check)."""
    return sum("generate-json-schema" in entry.get("args", []) for entry in taken["log"])


def asked_view(taken: dict) -> dict:
    """What a fake engine was asked, as compared: every start's arguments but the schema check's (it is counted apart,
    `schema_children`: the reference never starts one, and its folders are scratch ones named at random), and every
    byte it was sent, the add's client id a fresh uuid4 as `<uuid4>`."""
    log = [dict(entry) for entry in taken["log"] if "generate-json-schema" not in entry.get("args", [])]
    stdin = bytes.fromhex(taken["stdin"]).decode("utf-8", "replace")
    return {"log": log, "stdin": UUID4.sub(r"<uuid4>", stdin).splitlines()}


class RouteBase(AppBase):
    maxDiff = None

    def setUp(self):
        super().setUp()
        self.facts = facts()
        self.number = 0

    def case(self, fake_script, ops, *, world=None, route=ON, place="bin"):
        """A case of its own: a LOCALAPPDATA with the fake engine, a Codex home, `backend.new` and `backend.set` first.
        `route` is what `backend.set` carries (the named engine's flag is left false)."""
        self.number += 1
        root = self.scratch / ("case-%d" % self.number)
        root.mkdir(parents=True)
        root = root.resolve()
        local, home = root / "local", root / "codex-home"
        home.mkdir(parents=True)
        fake = Fake(local, fake_script)
        if place != "bin":
            moved = root / "elsewhere" / "codex.exe"
            moved.parent.mkdir(parents=True)
            fake.exe.replace(moved)
            (fake.folder / "fake.json").replace(moved.parent / "fake.json")
            fake.folder, fake.exe = moved.parent, moved
        env = {"LOCALAPPDATA": str(local), "ProgramW6432": r"C:\Program Files", "USERPROFILE": str(root / "profile")}
        state = {"env": env, "pid": 4242, "clock": 2000.0}
        state.update(world(fake, home) if callable(world) else world or {})
        head = [op("backend.new", str(home), str(fake.exe), False, self.facts["version"], self.facts["bundled"])]
        if route is not None:
            head.append(op("backend.set", dict(route)))
        return {"world": state, "ops": head + (ops(fake, home) if callable(ops) else ops)}, fake

    def unplaced(self, value):
        """`value` with the scratch folder, as JSON writes it, written `<scratch>` (each run has its own)."""
        text = json.dumps(value, ensure_ascii=False)
        for form in {str(self.scratch), str(self.scratch.resolve())}:
            text = text.replace(json.dumps(form, ensure_ascii=False)[1:-1], "<scratch>")
        return json.loads(text)

    def held(self, made: list, labels: list, *, tally: str, asked_too: bool = True) -> dict:
        """Every case through both sides; every op's two answers through `intended.held` as `<label> #<op> <name>` and,
        where `asked_too`, what each fake engine was asked as `<label> asked`. The verdicts by case name."""
        cases = [case for case, _ in made]
        fakes = [fake for _, fake in made]
        expected = self.reference_answers(cases)
        taken_reference = [own_cwd(fake.taken(), self.reference_cwd) for fake in fakes]
        asked_reference = [asked_view(each) for each in taken_reference]
        actual = self.rust_answers(cases)
        taken_rust = [own_cwd(fake.taken(), os.getcwd()) for fake in fakes]
        asked_rust = [asked_view(each) for each in taken_rust]
        # the schema children each side started, by label: (reference, rust)
        self.children = {label: (schema_children(theirs), schema_children(mine))
                         for label, theirs, mine in zip(labels, taken_reference, taken_rust)}
        self.assertEqual(len(expected), len(actual))
        expected, actual, asked_reference, asked_rust = (self.unplaced(each) for each in (
            expected, actual, asked_reference, asked_rust))
        verdicts = {}
        for want, got, case, label in zip(expected, actual, cases, labels):
            self.assertEqual(len(want["results"]), len(got["results"]), label)
            for index, (theirs, mine) in enumerate(zip(want["results"], got["results"])):
                operation = case["ops"][index]
                name = "%s #%d %s" % (label, index, operation["op"])
                verdicts[name] = intended.held(self, name, *alike(shown(operation, theirs), shown(operation, mine)))
        if asked_too:
            for theirs, mine, label in zip(asked_reference, asked_rust, labels):
                name = "%s asked" % label
                verdicts[name] = intended.held(self, name, theirs, mine)
        counts = {word: sum(v == word for v in verdicts.values()) for word in ("EQUAL", "INTENDED")}
        RECORD.append("%s: %d fake engines, %d answers: %d EQUAL, %d INTENDED" % (
            tally, len(cases), len(verdicts), counts["EQUAL"], counts["INTENDED"]))
        return verdicts


class RouteRuleDiff(RouteBase):
    def test_the_route_rule(self):
        tail = [op("backend.engine_checks"), op("backend.engine_checks"), op("backend.compatible"), op("backend.state")]
        made, labels = [], []

        def add(label, fake_script, route=ON, **more):
            made.append(self.case(fake_script, tail, route=route, **more))
            labels.append(label)

        # help PASS: nothing new is asked (no schema child), whatever the schema would say
        add("help passes, schema lists", script(schema="pass"))
        add("help passes, no schema command", script())
        add("help passes, route off", script(schema="pass"), route=OFF)
        # help could not run: no route, the tag's refusal (a help that times out takes 20 s, once on each side)
        add("help times out, schema lists", script(schema="pass", help={"stdout": HELP, "code": 0, "sleep": 25}))
        # help FAIL: the flags gone or an exit code - with a schema that lists the add and the delete the route is taken
        add("flags gone, schema lists", script(help_text=GONE, schema="pass"))
        add("flags gone, schema lists, plain form only", script(help_text=GONE, schema="plain_only"))
        add("help exits 2, schema lists", script(help_code=2, schema="pass"))
        add("one flag gone, schema lists", script(help_text=HELP.replace("--message", "--msg"), schema="pass"))
        add("flags gone, schema lists, named engine", script(help_text=GONE, schema="pass"), place="elsewhere",
            world=lambda fake, home: {"signers": {str(fake.exe).lower(): "OpenAI OpCo, LLC"}})
        # ... and with a schema that does not: nothing is accepted, as in v0.6.26
        for kind in ("none", "no_add", "no_delete", "no_input", "garbage"):
            add("flags gone, schema %s" % kind, script(help_text=GONE, schema=kind))
        add("help exits 2, schema none", script(help_code=2, schema="none"))
        # the route off: v0.6.26's answer, and no schema child
        add("flags gone, schema lists, route off", script(help_text=GONE, schema="pass"), route=OFF)
        add("flags gone, schema lists, route never named", script(help_text=GONE, schema="pass"), route=None)
        verdicts = self.held(made, labels, tally="nu11 route rule")
        self.assertIn("INTENDED", verdicts.values())
        routed_rows = ("flags gone, schema lists", "help exits 2, schema lists", "one flag gone, schema lists")
        for name, verdict in verdicts.items():
            label = name.rsplit(" #", 1)[0] if " #" in name else name.rsplit(" asked", 1)[0]
            decided = label.startswith(routed_rows) and "route off" not in label and "never named" not in label
            if decided and ("#4 " in name or "#5 " in name or name.endswith(" asked")):
                continue  # compatible(), the state and the engine's stamp kept: the route's differences
            self.assertEqual(verdict, "EQUAL", name)
        # the schema check is a child only the route starts: once (twice where `--experimental` is refused), only where
        # the help ran and no longer offers the flags, and never on the tag's side
        for label, (theirs, mine) in self.children.items():
            asked = "route off" not in label and "never named" not in label and label.startswith((
                "flags gone", "help exits 2", "one flag gone"))
            self.assertEqual(theirs, 0, label)
            if not asked:
                self.assertEqual(mine, 0, label)
            elif "plain form only" in label:
                self.assertEqual(mine, 2, label)
            else:
                self.assertIn(mine, (1, 2), label)  # twice where the engine refuses `--experimental` and the plain form is tried

BIG = {"big": {"head": '{"id": {id}, "result": {"x": "', "fill": "Z", "count": 1024 * 1024 * 2, "tail": '"}}'}}
GOOD = {"result": {"queuedSubmissionId": QUEUED}}


def routed(answer_entries=None, **more):
    """A fake engine that lost `codex queue`'s flags and whose schema lists the add and the delete: the route's engine,
    `answer_entries` what its app server answers to the add (a list of messages, one call)."""
    answers = {} if answer_entries is None else {"thread/queue/add": [answer_entries]}
    return script(help_text=GONE, schema="pass", answers=answers, **more)


class RouteRun(RouteBase):
    """A table of (label, fake engine script, ops, case options) run through both sides."""

    def run_rows(self, rows, tally, asked_too=True):
        made, labels = [], []
        for label, fake_script, ops, options in rows:
            made.append(self.case(fake_script, ops, **options))
            labels.append(label)
        return self.held(made, labels, tally=tally, asked_too=asked_too)

    def only_equal(self, verdicts, *prefixes):
        """Every verdict of a label starting with one of `prefixes` is EQUAL."""
        for name, verdict in verdicts.items():
            if name.startswith(prefixes):
                self.assertEqual(verdict, "EQUAL", name)


class RouteSendDiff(RouteRun):
    def test_every_answer_to_the_add(self):
        later = [op("backend.state"), op("results")]
        send = [op("backend.send", THREAD, "keep going", None)] + later
        rows = []
        answers = [
            ("accepted by queuedSubmissionId", [GOOD]),
            ("accepted by id", [{"result": {"id": QUEUED}}]),
            ("accepted by a nested queuedSubmission", [{"result": {"queuedSubmission": {"id": QUEUED}}}]),
            ("accepted by a nested item", [{"result": {"item": {"id": QUEUED}}}]),
            ("a result without an id", [{"result": {}}]),
            ("a result with an id that is no uuid", [{"result": {"queuedSubmissionId": "not-a-uuid"}}]),
            ("a result with an upper-case id", [{"result": {"queuedSubmissionId": QUEUED.upper()}}]),
            ("a null result", [{"result": None}]),
            ("a result that is a list", [{"result": [QUEUED]}]),
            ("an oversize result", [BIG, GOOD]),
            ("error -32600", [{"error": {"code": -32600, "message": "Invalid request"}}]),
            ("error -32601", [{"error": {"code": -32601, "message": "Method not found"}}]),
            ("error -32602", [{"error": {"code": -32602, "message": "Invalid params"}}]),
            ("error -32603", [{"error": {"code": -32603, "message": "Internal error"}}]),
            ("error -32000", [{"error": {"code": -32000, "message": "not signed in"}}]),
            ("an error without a code", [{"error": {"message": "x"}}]),
            ("an error whose code is text", [{"error": {"code": "-32600", "message": "x"}}]),
            ("a server request, then the receipt", [
                {"raw": '{"id": 77, "method": "item/tool/call", "params": {}}\n'},
                {"raw": '{"method": "thread/started", "params": {}}\n'}, GOOD]),
            ("another call's answer, then the receipt", [{"raw": '{"id": 99, "result": {}}\n'}, GOOD]),
            ("the helper exits after the add", [{"exit": 3}]),
            ("no answer in 25 s", []),
        ]
        for label, entries in answers:
            rows.append(("send, %s" % label, routed(entries), send, {}))
        for label, entries in answers[:1]:
            rows.append(("send, %s, named engine" % label, routed(entries), send, {
                "place": "elsewhere", "world": lambda fake, home: {"signers": {str(fake.exe).lower(): "OpenAI OpCo, LLC"}}}))
        # the helper cannot be opened: nothing was written, as a `codex queue` that never started
        for label, entry in (("the helper's initialize is refused", {"error": {"code": -32601, "message": "no"}}),
                             ("another home", {"result": {"codexHome": "C:\\elsewhere", "platformOs": "windows"}}),
                             ("another system", {"result": {"codexHome": "{home}", "platformOs": "linux"}})):
            rows.append(("send, %s" % label, script(help_text=GONE, schema="pass", answers={
                "initialize": [[entry]], "thread/queue/add": [[GOOD]]}), send, {}))
        # every launch guard, and what the prompt does to the line written
        for guard in ({"enter": True}, {"enter": False}, {"enter": 1}, {"enter": "raise"}, {"enter": True, "exit": "raise"}):
            rows.append(("send, guard %s" % json.dumps(guard, sort_keys=True), routed([GOOD]),
                         [op("backend.send", THREAD, "keep going", guard)] + later, {}))
            rows.append(("send_scoped, guard %s" % json.dumps(guard, sort_keys=True), routed([GOOD]),
                         [op("backend.send_scoped", THREAD, "keep going", guard)] + later, {}))
        for prompt in ("- keep going", 'say "hi" \\ there\\', "é 日本 \U0001f600", "a b\tc", "x" * 30000, "\\" * 100 + '"',
                       "line one\r\nline two"):
            rows.append(("send, prompt %d %s" % (len(prompt), prompt[:12].encode("unicode_escape").decode()),
                         routed([GOOD]), [op("backend.send", THREAD, prompt, None)] + later, {}))
        # a refused preflight is the tag's, with or without the route: nothing is written
        for label, thread, prompt in (("a thread that is no uuid", "not-a-uuid", "keep going"), ("no prompt", THREAD, ""),
                                      ("a prompt over the limit", THREAD, "x" * 30001), ("a NUL", THREAD, "nul\0here"),
                                      ("a prompt that is no text", THREAD, 5)):
            rows.append(("send, %s" % label, routed([GOOD]), [op("backend.send", thread, prompt, None)] + later, {}))
        # two sends and the engine's stamp: the second does not ask the engine's flags again
        rows.append(("two sends", routed([GOOD]), send + [op("backend.send", THREAD, "again", None)] + later, {}))
        verdicts = self.run_rows(rows, "nu11 route send")
        self.assertIn("INTENDED", verdicts.values())
        # the refused preflights are the tag's answer on both sides (no helper is opened for them)
        for name, verdict in verdicts.items():
            if name.startswith(("send, a thread that is no uuid", "send, no prompt", "send, a prompt over the limit",
                                "send, a NUL", "send, a prompt that is no text")) and " asked" not in name:
                self.assertEqual(verdict, "EQUAL", name)

    def test_the_helper_reads_and_deletes(self):
        later = [op("backend.state"), op("results"), op("said")]
        usage = [op("backend.usage")] + later
        delete = [op("backend.delete_queue", THREAD, QUEUED)] + later
        rows = []
        for label, entries, ops in (
                ("usage read", {"account/rateLimits/read": [[{"result": USAGE}]]}, usage),
                ("usage refused as unknown", {"account/rateLimits/read": [[{"error": {"code": -32601, "message": "gone"}}]]}, usage),
                ("usage with another home", {"initialize": [[{"result": {"codexHome": "C:\\elsewhere", "platformOs": "windows"}}]]}, usage),
                ("delete true", {"thread/queue/delete": [[{"result": {"deleted": True}}]]}, delete),
                ("delete false", {"thread/queue/delete": [[{"result": {"deleted": False}}]]}, delete),
                ("delete refused", {"thread/queue/delete": [[{"error": {"code": -32601, "message": "gone"}}]]}, delete),
                ("delete of a bad id", {}, [op("backend.delete_queue", "not-a-uuid", QUEUED)] + later),
                ("usage, usage, delete", {"account/rateLimits/read": [[{"result": USAGE}]]},
                 [op("backend.usage"), op("backend.usage"), op("backend.delete_queue", THREAD, QUEUED)] + later)):
            rows.append(("helper, %s" % label, script(help_text=GONE, schema="pass", answers=entries), ops, {}))
        for label, entries, ops in (("usage read", {"account/rateLimits/read": [[{"result": USAGE}]]}, usage),
                                    ("delete true", {"thread/queue/delete": [[{"result": {"deleted": True}}]]}, delete)):
            rows.append(("helper, %s, a PASS engine" % label, script(answers=entries), ops, {}))
        verdicts = self.run_rows(rows, "nu11 route helper")
        self.assertIn("INTENDED", verdicts.values())
        self.only_equal(verdicts, "helper, usage read, a PASS engine", "helper, delete true, a PASS engine")


class RouteReportDiff(RouteRun):
    def test_the_report(self):
        def reports(fake, home):
            root = home.parent
            spec = {"bundled": self.facts["bundled"], "reported": self.facts["reported"],
                    "cache_file": str(root / "cache.json"), "report_file": str(root / "report.json"),
                    "version": self.facts["version"]}
            return [op("backend.engine_checks"), op("registry.engine_from_backend"), op("registry.server_check"),
                    op("registry.live_report", spec, str(home), None, None, 1.79e9, True),
                    op("registry.live_view", spec, str(home), None, None, 1.79e9, True), op("backend.state")]
        rows = []
        rows.append(("report, flags gone, schema lists", script(help_text=GONE, schema="pass"), reports, {}))
        rows.append(("report, flags gone, schema lists, route off", script(help_text=GONE, schema="pass"), reports, {"route": OFF}))
        rows.append(("report, flags gone, schema lacks the add", script(help_text=GONE, schema="no_add"), reports, {}))
        rows.append(("report, flags gone, no schema command", script(help_text=GONE), reports, {}))
        rows.append(("report, a PASS engine", script(schema="pass"), reports, {}))
        rows.append(("report, a PASS engine, route off", script(), reports, {"route": OFF}))
        rows.append(("report, help exits 2, schema lists", script(help_code=2, schema="pass"), reports, {}))
        verdicts = self.run_rows(rows, "nu11 route report", asked_too=False)
        self.assertIn("INTENDED", verdicts.values())
        self.only_equal(verdicts, "report, a PASS engine", "report, flags gone, schema lists, route off")


class RouteLogDiff(RouteBase):
    def test_the_engine_sentences(self):
        words = [None, "verified", "structurally_compatible", "incompatible", "checked", "unknown", "", "Verified", 5]
        cases, labels = [], []
        for second in (False, True):
            for word in words:
                cases.append({"world": {}, "ops": [op("engine.log_words", word, second)]})
                labels.append("log %s route %s" % (json.dumps(word), "on" if second else "off"))
        expected = self.reference_answers(cases)
        actual = self.rust_answers(cases)
        verdicts = {}
        for want, got, label in zip(expected, actual, labels):
            verdicts[label] = intended.held(self, label, want["results"][0], got["results"][0])
        RECORD.append("nu11 route log: %d words, %d EQUAL, %d INTENDED" % (
            len(verdicts), sum(v == "EQUAL" for v in verdicts.values()), sum(v == "INTENDED" for v in verdicts.values())))
        self.assertIn("INTENDED", verdicts.values())
        for label, verdict in verdicts.items():
            if label.endswith("route off") or verdict == "INTENDED":
                continue
            # on the route the words that name the compatibility data's verdict beyond COMPATIBLE are the tag's own
            self.assertEqual(verdict, "EQUAL", label)


ROUTE_COMPATIBLE = ("is compatible: its local checks pass (`codex queue` no longer offers --thread/--message; Codex's app server "
                    "offers thread/queue/add, so continuations go through it), and the registry data in force does not verify "
                    "this build")
ROUTE_CHECKS_ONLY = ("passes its local checks (Codex's app server offers thread/queue/add; `codex queue` no longer offers "
                     "--thread/--message)")

# The own report's reader over logs whose engine lines are the route's sentences (the tag's `evidence.place` knows the tag's
# words only), the tag's own sentences and near ones: every record's engine, as `records.read` places it.
OWNREPORT = r'''
ENGINE, OLDER = fixtures.ENGINE, fixtures.OLDER
stamp, line = fixtures.stamp, fixtures.line
def lines(*texts):
    return "\n".join(texts).encode("utf-8") + b"\n"
def logs_home(files, **given):
    home = make(fixtures.BASE, log_files={}, **given)
    for name, data in files.items():
        (home.paths.logs_dir / name).write_bytes(data)
    return home
ROUTE_COMPATIBLE = %r
ROUTE_CHECKS_ONLY = %r

def said(when, version, words):
    return line(when, "engine %%s %%s. Delivery is still proven per interruption before anything is marked resumed." %% (version, words))

TAGS = {
    "compatible": "is compatible: its local checks pass (`codex queue` still offers --thread/--message), and the registry data in force does not verify this build",
    "checks only": "passes its local checks (`codex queue` still offers --thread/--message)",
}
SHAPES = {
    "the tag's compatible sentence": [said(fixtures.sep(12), OLDER, TAGS["compatible"]), said(fixtures.sep(14), ENGINE, TAGS["compatible"])],
    "the tag's checks-only sentence": [said(fixtures.sep(12), OLDER, TAGS["checks only"]), said(fixtures.sep(14), ENGINE, TAGS["checks only"])],
    "the route's compatible sentence": [said(fixtures.sep(12), OLDER, TAGS["compatible"]), said(fixtures.sep(14), ENGINE, ROUTE_COMPATIBLE)],
    "the route's checks-only sentence": [said(fixtures.sep(12), OLDER, TAGS["checks only"]), said(fixtures.sep(14), ENGINE, ROUTE_CHECKS_ONLY)],
    "the route's sentences on both engines": [said(fixtures.sep(12), OLDER, ROUTE_CHECKS_ONLY), said(fixtures.sep(14), ENGINE, ROUTE_COMPATIBLE)],
    "the route's sentence without the full stop": [line(fixtures.sep(14), "engine %%s %%s" %% (ENGINE, ROUTE_COMPATIBLE))],
    "the route's sentence cut short": [said(fixtures.sep(14), ENGINE, ROUTE_COMPATIBLE[:60])],
    "the route's sentence and a verified line": [said(fixtures.sep(14), ENGINE, ROUTE_COMPATIBLE), said(fixtures.sep(18), ENGINE, "is verified: its local checks pass, and the registry data in force verifies this build")],
    "the route's sentence, then the incompatible line": [said(fixtures.sep(14), ENGINE, ROUTE_COMPATIBLE), said(fixtures.sep(16), ENGINE, "passes its local checks, but the registry data in force marks it incompatible; nothing is sent while that data is in force")],
    "the route's sentence quoted inside another line": [line(fixtures.sep(14), "note: " + said(fixtures.sep(1), ENGINE, ROUTE_COMPATIBLE))],
    "a near sentence": [said(fixtures.sep(14), ENGINE, ROUTE_COMPATIBLE.replace("thread/queue/add", "thread/queue/list"))],
}
# each shape reads at its own second, so that no two cases carry one name (the case names hold no path)
for number, (name, lines_of) in enumerate(SHAPES.items()):
    for watcher_report in (fixtures.watcher(), None):
        extra = {} if watcher_report is None else {"watcher_report": watcher_report}
        home = logs_home({"auto-resume.log": lines(*lines_of, line(fixtures.sep(20), "tick"))}, **extra)
        for asked in (None, ENGINE, OLDER, "0.158.0"):
            read_case(home, asked, view="raw" if watcher_report is not None else None, now=NOW + number)
        state_cases(home)
finish()
''' % (ROUTE_COMPATIBLE, ROUTE_CHECKS_ONLY)


class RouteOwnReportDiff(advreport.ReportDiff):
    def test_the_own_report_places_the_route_lines(self):
        from rustdiff.diffs_advreport_records import PRELUDE as RECORDS_PRELUDE
        found = self.family(RECORDS_PRELUDE + OWNREPORT, label="nu11 ownreport", expect_cases=50, readonly=True)
        RECORD.append("nu11 ownreport: %d cases over %d log shapes" % (len(found["cases"]), 11))


# The advanced edition's automatic check and core's discovery on an engine whose `queue --help` lost the flags.
class RouteAutocheckDiff(advcodex.AdvCodexDiff):
    def plain(self, value, profile):
        """`value` with this run's random folders written as <profile> and <root>, so that the same difference reads the
        same on every run."""
        if isinstance(value, str):
            # the schema check's own scratch folder (in the machine's temp folder, named at random)
            value = re.sub(r"^[A-Za-z]:[^\"]*?" + chr(92) * 2 + r"car-schema-[0-9a-f]+", "<schema scratch>", value, flags=re.IGNORECASE)
            for folder, word in ((profile, "<profile>"), (self.root, "<root>")):
                value = re.sub(re.escape(str(folder)), lambda _: word, value, flags=re.IGNORECASE)
            return value
        if isinstance(value, list):
            return [self.plain(each, profile) for each in value]
        if isinstance(value, dict):
            return {key: self.plain(each, profile) for key, each in value.items()}
        return value

    def keyless(self, cases, answers):
        """The answers with the engine's file stamp (a hash of its random path, its size, its time) written as <key>; the
        stamps themselves are returned, each side's, to be held equal."""
        stamps, made = [], []
        for case, answer in zip(cases, answers):
            if case[0] == "ac.engine_key" and isinstance(answer, dict) and "ok" in answer:
                stamps.append(answer["ok"])
                answer = {"ok": "<key>"}
            elif isinstance(answer, dict) and isinstance(answer.get("ok"), dict) and "key" in answer["ok"]:
                stamps.append(answer["ok"]["key"])
                answer = {"ok": dict(answer["ok"], key="<key>")}
            made.append(answer)
        return made, stamps

    def readable(self, files, profile):
        """The files left, each as its text (an autocheck record without its stamp) rather than as hex."""
        made = {}
        for name, hexed in files.items():
            text = bytes.fromhex(hexed).decode("utf-8", "replace")
            if name.endswith("autocheck.json"):
                try:
                    record = json.loads(text)
                    record["key"] = "<key>"
                    text = json.dumps(record, sort_keys=True)
                except ValueError:
                    pass
            made[self.plain(name, profile)] = self.plain(text, profile)
        return made

    def scene_held(self, label, cases, setup, folders, *, world, engines, profile=None):
        """advcodex's scene, the engines' logs through the rails as well (the route asks the schema once more); the run's
        random folders are written as <profile> and <root>, and the file stamps held equal apart."""
        profile = profile or self.fresh(label)
        request = {"world": world, "cases": cases}
        left = []
        for ask in (advcodex.ask_reference, advcodex.ask_rust):
            for folder in folders:
                shutil.rmtree(folder, ignore_errors=True)
            for engine in engines:
                engine.clear_log()
            setup()
            answers = ask(request, profile)
            left.append((answers, advcodex.snapshot(folders), [advcodex.engine_log(engine.folder) for engine in engines]))
        (want, want_files, want_log), (got, got_files, got_log) = left
        want, want_stamps = self.keyless(cases, want)
        got, got_stamps = self.keyless(cases, got)
        self.assertEqual(want_stamps, got_stamps, "%s: the engine's file stamp" % label)
        want, got = self.plain(want, profile), self.plain(got, profile)
        self.compare(label, cases, want, got)
        want_files, got_files = self.readable(want_files, profile), self.readable(got_files, profile)
        for name in sorted(set(want_files) | set(got_files)):
            intended.held(self, "%s files %s" % (label, name), want_files.get(name), got_files.get(name))
        intended.held(self, "%s asked" % label, self.plain(want_log, profile), self.plain(got_log, profile))

    def engine(self, kind):
        return self.engine_in(self.root / ("engine-%s" % kind.replace(" ", "-").replace(",", "")), kind)

    def engine_in(self, folder, kind):
        script_, files = diffs_autocheck.engine_script("whole")
        if kind != "whole":
            # the advanced edition's own schema fixture, which lists the add and the delete (as the engine of the route does)
            script_["help"] = {"stdout": "Usage: codex queue --to <T> --text <M>\n"}
            files["schema.json"] = json.dumps(schema_document("no_add" if kind == "route, no add" else "pass"))
            if kind == "route, exit 2":
                script_["help"] = {"stdout": "Usage: codex queue\n", "code": 2}
        return Engine(folder, script_, files)

    def test_the_autocheck_and_discovery_on_the_route(self):
        kinds = ("whole", "route", "route, exit 2", "route, no add")
        for second in (True, False):
            for kind in kinds:
                engine = self.engine(kind)
                world = {"signers": {engine.exe.lower(): diffs_autocheck.SIGNER}, "second_route": second}
                label = "route %s, %s" % ("on" if second else "off", kind)
                self.scene_held("%s, run and probe" % label, [["ac.engine_key", engine.exe], ["ac.run_engine", engine.exe],
                                                               ["ac.probe_engine", engine.exe]], lambda: None, [], world=world,
                                engines=[engine])
                home = self.root / ("tend-%s" % label.replace(" ", "-").replace(",", ""))
                codex = self.root / ("tend-codex-%s" % label.replace(" ", "-").replace(",", ""))

                def setup(home=home, codex=codex):
                    home.mkdir(parents=True)
                    codex.mkdir(parents=True, exist_ok=True)
                cases = [["ac.reset"], ["iu.reset"], ["ac.tend", str(home), diffs_autocheck.NOW],
                         ["iu.tell", str(home), engine.exe, str(codex)], ["ac.tend", str(home), diffs_autocheck.NOW],
                         ["ac.read_record", str(home / "config" / "advanced")], ["iu.backend", str(home)]]
                self.scene_held("%s, tend and the engine in use" % label, cases, setup, [home], world=world, engines=[engine])
        RECORD.append("nu11 autocheck: run, probe, tend and the engine in use over %d engines, the route on and off" % len(kinds))
        # discovery: the one engine in the official folder under the scratch LOCALAPPDATA is the only candidate
        for second in (True, False):
            for kind in ("route", "whole"):
                profile = self.fresh("discovery")
                engine = Engine(profile / "OpenAI" / "Codex" / "bin" / ("%040x" % 1), *diffs_autocheck.engine_script("whole"))
                if kind == "route":
                    engine = self.engine_in(profile / "OpenAI" / "Codex" / "bin" / ("%040x" % 1), "route")
                self.scene_held("route %s, discovery of the one %s engine" % ("on" if second else "off", kind),
                                [["iu.reset"], ["iu.backend", None], ["iu.home", None]], lambda: None, [],
                                world={"second_route": second}, engines=[engine], profile=profile)


# The one measurement and the one methods row the MQR probe (seat nu11p) adds: slices of what the vocabulary and the
# protocol tables hold, so that the entry names what differs and nothing else.
MQR = r'''
import enum
from codex_auto_resume_advanced import vocabulary
enums = {name: cls for name, cls in vars(vocabulary).items()
         if isinstance(cls, type) and issubclass(cls, enum.Enum) and cls.__module__ == vocabulary.__name__}
cases = [["vocab.parse", "Measurement", word] for word in ("mqr", "MQR", "mqr ", "m2b", "mq", "mr")]
ops = {"vocab.parse": lambda name, text: enums[name](text).value}
finish(cases, ops)
'''


class RouteMqrVocabularyDiff(advdiff.AdvDiff):
    def test_the_probe_is_a_measurement(self):
        self.family(MQR, label="nu11 mqr vocabulary", expect_ops=6)


class RouteMqrMethodsDiff(advcodex.AdvCodexDiff):
    def test_the_probe_has_its_methods_row(self):
        self.same("nu11 mqr methods", [["pr.methods_for", word] for word in ("mqr", "m2b", "mq", "mr")])
