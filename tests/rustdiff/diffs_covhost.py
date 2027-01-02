"""Bridge and host code no diff reached, held to v0.6.26.

* OnceWordsDiff   - `oncewords.OnceWords` (car-control `oncewords.rs`) op by op over one scratch file of every kind: the
                    same ops through the tag's class and through car-harness `covhost.oncewords`, each answer (or the
                    class it raised) and the file's bytes after each op compared. `restore`, `prune` and `unchanged`
                    are the engine's (the watcher's join/engine.rs hands car-control's file to car-engine), which no
                    bridge or engine diff reached: the engine diffs ask the test's own Python file back.
* AppHomesDiff    - `homefind.app_homes` over scratch LOCALAPPDATA folders holding the Codex app's list in its own
                    place, in its package's place, or both; good, damaged, empty, oversized, capped, doubled BOM,
                    deep, not UTF-8, odd white space and half of a surrogate pair. Never None: the tag reads this PC's
                    LOCALAPPDATA then.
* PluggedToolsDiff - `mcp.tools.plugged_tools` over declarations of every shape (car-control `mcp/tools.rs`
                    `plugged_tools`, `declared`, `plugged_name`).
* SurfacePlugDiff - a plug's P10 answers through the real streams: the MCP server's tools/list and tools/call to a
                    plug's own tool (`_plugged_tools`, `_plugged_call`) and the diagnostics bundle's EXTRA
                    (`_redacted`), the world's `surface_plug` standing in for the edition's plug on both sides (here:
                    `edition.plug` patched; car-harness: `covhost::SurfacePlug`).

Run by run.py; never by the lanes' discovery.
"""
from __future__ import annotations

import json
from pathlib import Path
import shutil
import tempfile
from unittest import mock

from rustdiff import actworld as aw
from rustdiff import core, intended, reference
from rustdiff import diffs_bridge_acting as acting
from rustdiff import diffs_mcp as mcp

RECORD: list[str] = []

K = [str(n) * 64 for n in range(1, 10)]
NOW = 1_790_000_000.0


def dumped(value) -> str:
    return json.dumps(value, ensure_ascii=False)


def run_reference(script: str, spec: dict, profile: Path):
    folder = Path(tempfile.mkdtemp(prefix="car-v0627-covhost-spec-"))
    profile.mkdir(parents=True, exist_ok=True)
    try:
        (folder / "spec.json").write_text(json.dumps(spec, ensure_ascii=False), encoding="utf-8")
        done = reference.run(script, folder / "spec.json", profile=profile)
    finally:
        shutil.rmtree(folder, ignore_errors=True)
    if done.returncode != 0:
        raise AssertionError("the reference failed: %s" % done.stderr[-3000:].decode("utf-8", "replace"))
    return json.loads(done.stdout.decode("utf-8"))


class Base(acting.ActingBase):
    def fresh(self, name: str) -> Path:
        folder = Path(tempfile.mkdtemp(prefix="car-v0627-covhost-%s-" % name))
        self.addCleanup(shutil.rmtree, folder, True)
        return folder

    def rust(self, call: str, **fields):
        _, line = self.harness.call(call, **fields)
        reply = json.loads(line.decode("utf-8"))["reply"]
        self.assertTrue(reply.get("ok"), line[:600])
        return reply["value"]


# ------------------------------------------------------------------------------------------ oncewords
ONCE_SCRIPT = r'''
import json, sys
from pathlib import Path
spec = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
from codex_auto_resume import oncewords
path = Path(spec["path"])
words = oncewords.OnceWords(path)
out = []
for op in spec["ops"]:
    name, args = op[0], op[1:]
    try:
        if name == "held":
            answer = words.held()
        elif name == "words":
            answer = words.words(args[0])
        elif name == "count":
            answer = words.count()
        elif name == "put":
            guard = None
            if len(args) > 3 and args[3]:
                def guard():
                    raise RuntimeError("guard")
            answer = words.put(args[0], args[1], args[2], guard)
        elif name == "remove":
            answer = words.remove(args[0])
        elif name == "unchanged":
            answer = words.unchanged(args[0], args[1])
        elif name == "restore":
            answer = words.restore(args[0], args[1], args[2])
        elif name == "prune":
            keep = set(args[0])
            answer = words.prune(lambda key: key in keep)
        else:
            answer = {"raised": "UnknownOp"}
    except oncewords.OnceWordsError as exc:
        answer = {"raised": "OnceWordsError", "message": str(exc), "code": exc.code}
    except Exception as exc:
        answer = {"raised": type(exc).__name__}
    out.append([answer, path.read_bytes().hex() if path.is_file() else None])
sys.stdout.write(json.dumps(out, ensure_ascii=False))
'''

GOOD = {K[0]: {"text": "Please go on.", "written_at": 1789999000}, K[1]: {"text": "Second words.", "written_at": 1.5}}
MIXED = {K[0]: {"text": "Kept.", "written_at": 1789999000.25}, K[1].upper(): {"text": "upper", "written_at": 1},
         " " + K[2]: {"text": "space", "written_at": 1}, K[3]: {"text": "bool", "written_at": True},
         K[4]: {"text": "negative", "written_at": -1}, K[5]: {"text": 5, "written_at": 1}, K[6]: ["no", "dict"],
         K[7]: {"text": "", "written_at": 1}, K[8]: {"written_at": 2}, "short": {"text": "x", "written_at": 1}}


def once_files() -> list:
    """(label, bytes or None for no file, or "dir" for a folder in its place, or "nofolder")."""
    big = json.dumps({K[0]: {"text": "x" * 100, "written_at": 1}}).encode("utf-8")
    fifty_one = {("%064x" % (n + 1)): {"text": "w%d" % n, "written_at": n} for n in range(51)}
    fifty = {("%064x" % (n + 1)): {"text": "w%d" % n, "written_at": n} for n in range(50)}
    return [("no file", None), ("no folder", "nofolder"), ("a folder in its place", "dir"),
            ("two entries", json.dumps(GOOD).encode("utf-8")),
            ("entries of every kind", json.dumps(MIXED, ensure_ascii=False).encode("utf-8")),
            ("a NaN and an infinity", ('{"%s": {"text": "nan", "written_at": NaN}, "%s": {"text": "inf", '
                                       '"written_at": Infinity}, "%s": {"text": "ok", "written_at": 3}}'
                                       % (K[0], K[1], K[2])).encode("utf-8")),
            ("a whole number too large for a float", ('{"%s": {"text": "huge", "written_at": 1%s}}'
                                                      % (K[0], "0" * 400)).encode("utf-8")),
            ("fifty-one entries", json.dumps(fifty_one).encode("utf-8")),
            ("fifty entries", json.dumps(fifty).encode("utf-8")),
            ("not JSON", b"{"), ("a list", b"[]"), ("a number", b"5"), ("empty", b""),
            ("a byte order mark", b"\xef\xbb\xbf" + json.dumps(GOOD).encode("utf-8")),
            ("not UTF-8", b'{"' + K[0].encode() + b'": {"text": "\xff", "written_at": 1}}'),
            ("past the size limit", big + b" " * (512 * 1024 + 1 - len(big))),
            ("at the size limit", big + b" " * (512 * 1024 - len(big))),
            ("deep", b"[" * 100_000 + b"]" * 100_000)]


def once_ops() -> list:
    return [["held"], ["count"], ["words", K[0]], ["words", K[9 - 1]], ["unchanged", K[0], "Please go on."],
            ["unchanged", K[0], "other"], ["unchanged", K[2], None], ["restore", K[0], "Back.", NOW],
            ["restore", K[3], "Restored.", NOW + 1], ["restore", K[4], "", NOW], ["restore", K[4], 5, NOW],
            ["unchanged", K[3], "Restored."], ["put", K[5], "Set now.", NOW + 2],
            ["put", K[5], "Set again.", NOW + 3], ["put", K[6], "Guarded.", NOW, True],
            ["put", K[6].upper(), "Upper.", NOW], ["put", " " + K[6], "Spaced.", NOW], ["put", "", "x", NOW],
            ["put", K[6], 5, NOW], ["put", K[6], "", NOW], ["put", K[6], "x" * 5000, NOW],
            ["put", K[6], "line\nbreak", NOW], ["held"], ["prune", [K[0], K[3], K[5]]], ["prune", [K[0], K[3], K[5]]],
            ["remove", K[3]], ["remove", K[8]], ["prune", []], ["held"], ["count"], ["prune", []]]


def fill_ops() -> list:
    """Fifty words, then a fifty-first put and restore (too many), then the first taken."""
    ops = [["put", "%064x" % (n + 101), "Fill %d." % n, NOW + n] for n in range(50)]
    return ops + [["put", K[0], "One more.", NOW], ["restore", K[0], "One more.", NOW], ["count"],
                  ["remove", "%064x" % 101], ["restore", K[0], "One more.", NOW], ["count"]]


class OnceWordsDiff(Base):
    def lay(self, folder: Path, content) -> Path:
        if content == "nofolder":
            return folder / "missing" / "once-words.json"
        path = folder / "config" / "once-words.json"
        path.parent.mkdir(parents=True)
        if content == "dir":
            path.mkdir()
        elif content is not None:
            path.write_bytes(content)
        return path

    def both(self, label: str, content, ops: list):
        answers = []
        for side in ("reference", "rust"):
            folder = self.fresh("once")
            path = self.lay(folder, content)
            if side == "reference":
                answers.append(run_reference(ONCE_SCRIPT, {"path": str(path), "ops": ops}, folder / "profile"))
            else:
                answers.append(self.rust("covhost.oncewords", path=str(path), ops=ops))
        expected, actual = answers
        self.assertEqual(len(actual), len(expected), label)
        for index, (want, got) in enumerate(zip(expected, actual)):
            if content == "dir" and ops[index] == ["count"]:
                intended.held(self, "%s count #%d" % (label, index), want[0], got[0])
                got = [want[0], *got[1:]]
            self.assertEqual(dumped(got), dumped(want), "%s: op %d %r" % (label, index, ops[index]))
        return len(ops)

    def test_every_op_over_every_file(self):
        count = 0
        for label, content in once_files():
            with self.subTest(label):
                count += self.both(label, content, once_ops())
        RECORD.append("oncewords: %d ops over %d files compared" % (count, len(once_files())))

    def test_fifty_and_one_more(self):
        count = self.both("filled from nothing", None, fill_ops())
        RECORD.append("oncewords: %d ops filling to the cap equal" % count)


# ------------------------------------------------------------------------------------------ app_homes
APP_SCRIPT = r'''
import json, sys
from pathlib import Path
spec = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
from codex_auto_resume import homefind
# ASCII: half of a surrogate pair cannot be written to a UTF-8 stream as it is.
sys.stdout.write(json.dumps([homefind.app_homes(base) for base in spec["bases"]]))
'''

DIRECT = ("OpenAI", "Codex", "chrome-native-hosts-v2.json")


def package_path(base: Path) -> Path:
    from codex_auto_resume.domain.ids import CODEX_APP_FAMILY  # the worktree's own, as the tag's: a fixed id

    return base.joinpath("Packages", CODEX_APP_FAMILY, "LocalCache", "Local", *DIRECT)


def app_list(*homes, extra=None) -> bytes:
    entries = [{"paths": {"codexHome": home}} if not isinstance(home, tuple) else home[0] for home in homes]
    document = {"entries": entries}
    document.update(extra or {})
    return json.dumps(document, ensure_ascii=False).encode("utf-8")


def app_cases() -> list:
    """(label, {"direct": bytes or "dir", "package": bytes or "dir"})."""
    good = app_list("C:\\Users\\ExampleUser\\.codex", "  D:\\codex-two  ", "", "   ", ({"paths": {"codexHome": 5}},),
                    ({"paths": {}},), ({"paths": "C:\\x"},), ({"other": 1},), ("not a dict",), "C:\\Users\\ExampleUser\\.codex")
    many = json.dumps({"entries": [{"paths": {"codexHome": "C:\\h%d" % n}} for n in range(300)]}).encode("utf-8")
    pad = lambda data, size: data[:-1] + b" " * (size - len(data)) + data[-1:]  # noqa: E731
    small = app_list("C:\\limit")
    return [
        ("nothing there", {}),
        ("its own place", {"direct": good}),
        ("the package's place", {"package": good}),
        ("both: its own place wins", {"direct": app_list("C:\\own"), "package": app_list("C:\\package")}),
        ("an empty list in its own place ends the look", {"direct": app_list(), "package": app_list("C:\\package")}),
        ("its own place not JSON", {"direct": b"{", "package": app_list("C:\\package")}),
        ("its own place a list", {"direct": b"[]", "package": app_list("C:\\package")}),
        ("entries not a list", {"direct": b'{"entries": {"a": 1}}', "package": app_list("C:\\package")}),
        ("no entries", {"direct": b'{"other": []}'}),
        ("a byte order mark", {"direct": b"\xef\xbb\xbf" + app_list("C:\\bom")}),
        ("two byte order marks", {"direct": b"\xef\xbb\xbf\xef\xbb\xbf" + app_list("C:\\bom"),
                                  "package": app_list("C:\\package")}),
        ("not UTF-8", {"direct": b'{"entries": [{"paths": {"codexHome": "C:\\\\\xff"}}]}'}),
        ("past 256 entries", {"direct": many}),
        ("at the size limit", {"direct": pad(small, 1024 * 1024)}),
        ("past the size limit", {"direct": pad(small, 1024 * 1024 + 1), "package": app_list("C:\\package")}),
        ("deep", {"direct": b'{"entries": ' + b"[" * 100_000 + b"]" * 100_000 + b"}", "package": app_list("C:\\p")}),
        ("NaN and Infinity", {"direct": b'{"entries": [{"paths": {"codexHome": "C:\\\\n"}, "x": NaN}], "y": Infinity}'}),
        ("white space of every kind", {"direct": app_list("\u3000C:\\wide\u3000", "\x1cC:\\sep\x1f", "\x85C:\\nel",
                                                          "\u200bC:\\zero-width", "\tC:\\tab\r\n")}),
        ("half of a surrogate pair", {"direct": b'{"entries": [{"paths": {"codexHome": "C:\\\\a\\ud800"}}, '
                                                b'{"paths": {"codexHome": "C:\\\\b"}}]}'}),
        ("a whole surrogate pair", {"direct": b'{"entries": [{"paths": {"codexHome": "C:\\\\\\ud83d\\ude00"}}]}'}),
        ("a folder in its own place", {"direct": "dir", "package": app_list("C:\\package")}),
        ("duplicate keys", {"direct": b'{"entries": [], "entries": [{"paths": {"codexHome": "C:\\\\last"}}]}'}),
    ]


class AppHomesDiff(Base):
    def test_the_apps_list_of_every_kind(self):
        root = self.fresh("apps")
        bases = ["", str(root / "no-such-folder")]
        for index, (label, places) in enumerate(app_cases()):
            base = root / ("b%02d" % index)
            base.mkdir()
            for where, data in places.items():
                path = base.joinpath(*DIRECT) if where == "direct" else package_path(base)
                path.parent.mkdir(parents=True, exist_ok=True)
                if data == "dir":
                    path.mkdir()
                else:
                    path.write_bytes(data)
            bases.append(str(base))
        expected = run_reference(APP_SCRIPT, {"bases": bases}, root / "profile")
        actual = self.rust("covhost.app_homes", bases=bases)
        labels = ["empty", "no such folder"] + [label for label, _ in app_cases()]
        self.assertEqual(len(actual), len(expected))
        for label, want, got in zip(labels, expected, actual):
            with self.subTest(label):
                self.assertEqual(json.dumps(got), json.dumps(want), label)
        RECORD.append("app_homes: %d LOCALAPPDATA folders equal" % len(bases))


# ------------------------------------------------------------------------------------------ plugged_tools
TOOLS_SCRIPT = r'''
import json, sys
from pathlib import Path
spec = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
from codex_auto_resume.mcp import tools
sys.stdout.write(json.dumps([tools.plugged_tools(case) for case in spec["cases"]], ensure_ascii=False))
'''

TOOL = {"name": "measure_it", "title": "Measure", "description": "Reads one thing.",
        "inputSchema": {"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"],
                        "additionalProperties": False},
        "annotations": {"readOnlyHint": True, "destructiveHint": False}}


def tool(**changes) -> dict:
    made = json.loads(json.dumps(TOOL))
    for key, value in changes.items():
        if key.startswith("schema_"):
            made["inputSchema"][key[7:]] = value
        elif value is DROP:
            made.pop(key, None)
        else:
            made[key] = value
    return made


DROP = object()


def tool_cases() -> list:
    names = ["abc", "ab", "a" * 64, "a" * 65, "Abc", "1bc", "a-b", "a_b", "a9_", "\u00e9tude", "get_status",
             "open_settings", "measure\u00ad", ""]
    singles = [tool(name=name) for name in names]
    singles += [tool(name=5), tool(name=DROP), tool(description=DROP), tool(description=None), tool(description=5),
                tool(title=DROP), tool(title=None), tool(title=5), tool(title=""), tool(inputSchema=DROP),
                tool(inputSchema=[]), tool(schema_type="array"), tool(schema_type=None),
                tool(schema_additionalProperties=True), tool(schema_additionalProperties=0),
                tool(schema_additionalProperties=None), tool(schema_properties=[]), tool(schema_properties={}),
                tool(schema_properties={"id": "string"}), tool(schema_properties={"id": {}, "n": {"type": "number"}}),
                tool(schema_required=DROP), tool(schema_required="id"), tool(schema_required=[5]),
                tool(schema_required=["id", "other"]), tool(schema_required=[]), tool(schema_required=["id", "id"]),
                tool(annotations=DROP), tool(annotations=[]), tool(annotations={"readOnlyHint": True}),
                tool(annotations={"readOnlyHint": 1, "destructiveHint": False}),
                tool(annotations={"readOnlyHint": True, "destructiveHint": None}),
                tool(annotations={"readOnlyHint": False, "destructiveHint": True, "idempotentHint": "x"}),
                tool(extra="dropped", outputSchema={"type": "object"}), "junk", None, 5, []]
    for each in singles:
        for key in [k for k, v in list(each.items()) if v is DROP] if isinstance(each, dict) else []:
            each.pop(key)
    for each in singles:
        if isinstance(each, dict) and isinstance(each.get("inputSchema"), dict):
            for key in [k for k, v in list(each["inputSchema"].items()) if v is DROP]:
                each["inputSchema"].pop(key)
    lists = [[each] for each in singles]
    lists += [[tool(), tool()], [tool(), tool(name="second_tool"), tool(name="measure_it", title="again")],
              [tool(name="get_status"), tool()], singles, list(reversed(singles))]
    return lists + [None, {}, "measure_it", 5, {"tools": [TOOL]}]


class PluggedToolsDiff(Base):
    def test_declarations_of_every_shape(self):
        cases = tool_cases()
        expected = run_reference(TOOLS_SCRIPT, {"cases": cases}, self.fresh("tools") / "profile")
        actual = self.rust("covhost.plugged_tools", cases=cases)
        self.assertEqual(len(actual), len(expected))
        for index, (want, got) in enumerate(zip(expected, actual)):
            self.assertEqual(dumped(got), dumped(want), "case %d: %r" % (index, cases[index]))
        RECORD.append("plugged_tools: %d declaration lists equal" % len(cases))


# ------------------------------------------------------------------------------------------ a plug's surfaces
PLUG_HOOK = r'''
if world.get("surface_plug") is not None:
    from codex_auto_resume import edition as _edition
    from codex_auto_resume.domain.plug import DEFER as _DEFER, Plug as _Plug
    _plug_spec = world["surface_plug"]

    def _plug_answer(spec, facts):
        if isinstance(spec, dict) and "$raise" in spec:
            raise RuntimeError("the plug broke")
        if spec == "$echo":
            return {"summary": "echo", "data": {"echo": facts}}
        return spec

    class _SurfacePlug(_Plug):
        __slots__ = ()

        def surface(self, name, facts):
            if name != "mcp":
                return _plug_answer(_plug_spec[str(name)], facts) if str(name) in _plug_spec else _DEFER
            if facts.get("request") == "tools":
                if "mcp_tools" not in _plug_spec:
                    return _DEFER
                return _plug_answer(_plug_spec["mcp_tools"], facts) if isinstance(_plug_spec["mcp_tools"], dict) \
                    else {"tools": _plug_spec["mcp_tools"]}
            calls = _plug_spec.get("mcp_calls") or {}
            if facts.get("tool") in calls:
                return _plug_answer(calls[facts["tool"]], facts)
            return _plug_answer(_plug_spec["mcp_call"], facts) if "mcp_call" in _plug_spec else _DEFER

    _the_plug = _SurfacePlug()
    _edition.plug = lambda *_args, **_kwargs: _the_plug
'''


class SurfacePlugDiff(Base):
    def setUp(self):
        super().setUp()
        patcher = mock.patch.object(aw, "HOOK", aw.HOOK + PLUG_HOOK)
        patcher.start()
        self.addCleanup(patcher.stop)

    def mcp_stream(self, plug: dict, *messages, label: str):
        stream = mcp.mcp_lines(*messages)
        world = {"watcher_running": False, "compat_view": mcp.absent_view(), "surface_plug": plug}
        mcp.McpBase.mcp_both(self, "acts", stream=stream, world=world, label=label)

    def test_a_plugs_tools_and_calls_at_the_mcp_server(self):
        listing = {"jsonrpc": "2.0", "id": 1, "method": "tools/list"}
        loose = dict(TOOL, name="loose_tool", inputSchema=dict(TOOL["inputSchema"], additionalProperties=True))
        offered = [TOOL, dict(TOOL, name="get_status"), dict(TOOL, name="Bad Name"), loose,
                   dict(TOOL, name="second_tool", extra="x", inputSchema={"type": "object", "properties": {},
                                                                          "additionalProperties": False}),
                   dict(TOOL), "junk"]
        answers = [("echo", "$echo"), ("a refusal", {"refused": "  no advanced capability has that id  "}),
                   ("a long refusal", {"refused": "r" * 400}), ("a blank refusal", {"refused": "   ",
                                                                                    "summary": "s", "data": {}}),
                   ("a refusal that is no text", {"refused": 5, "summary": "fine", "data": {"n": 1}}),
                   ("a long summary", {"summary": "s" * 700, "data": {"k": [1, 2.5, None, True]}}),
                   ("a summary without data", {"summary": "no data"}), ("data not a dict", {"summary": "s", "data": []}),
                   ("a summary that is no text", {"summary": 5, "data": {}}), ("an empty answer", {}),
                   ("a list", [1, 2]), ("a word", "measured"), ("the hook raises", {"$raise": "RuntimeError"})]
        count = 0
        self.mcp_stream({"mcp_tools": offered}, listing, label="tools/list with a plug's tools")
        self.mcp_stream({}, listing, mcp.call("measure_it", {"id": "m1"}, ident=2), label="a plug that defers")
        self.mcp_stream({"mcp_tools": {"$raise": "RuntimeError"}}, listing, label="a plug whose tools raise")
        self.mcp_stream({"mcp_tools": "junk"}, listing, label="tools that are no list")
        for label, answer in answers:
            with self.subTest(label):
                self.mcp_stream({"mcp_tools": offered, "mcp_call": answer}, listing,
                                mcp.call("measure_it", {"id": "m1"}, ident=2),
                                mcp.call("second_tool", {}, ident=3),
                                mcp.call("measure_it", {}, ident=4),
                                mcp.call("measure_it", {"id": "m1", "arm": True}, ident=5),
                                mcp.call("get_status", {}, ident=6),
                                mcp.call("loose_tool", {"id": "x"}, ident=7),
                                label="a plug's tool answers %s" % label)
                count += 1
        self.mcp_stream({"mcp_tools": offered, "mcp_calls": {"second_tool": {"summary": "second", "data": {}}},
                         "mcp_call": {"refused": "not this one"}},
                        mcp.call("second_tool", {}, ident=1), mcp.call("measure_it", {"id": "\u00e9\U0001f600"}, ident=2),
                        label="answers per tool")
        RECORD.append("surface plug: tools/list and %d call streams through the MCP server equal" % (count + 5))

    def test_a_plugs_diagnostics_fields_are_redacted(self):
        user = "C:\\Users\\ExampleUser\\x"
        fields = [("words and keys", {"user ExampleUser": user, "thread": acting.T1, "nested": {
                      "list": [user, 5, 2.5, None, True, {"mail someone@example.com": "\\\\server\\share\\f"}]}}),
                  ("empty", {}), ("a list", [user]), ("a word", user), ("the hook raises", {"$raise": "RuntimeError"}),
                  ("odd text", {"\u05e9\u05dc\u05d5\u05dd": "\u0130stanbul \U0001f600 0123456789abcdef0123"})]
        for label, added in fields:
            with self.subTest(label):
                def build(ws):
                    return [acting.request("diagnostics", {"path": str(ws / "out" / "bundle.json")}, ident=1)]
                self.run_both("acts", requests=build, world={"surface_plug": {"diagnostics": added}},
                              label="bundle with a plug's fields: " + label)
        RECORD.append("surface plug: %d diagnostics bundles with a plug's fields equal" % len(fields))


class OnceWordsBridgeDiff(Base):
    """`once-words` through the bridge over a file whose time is a whole number too large for a float: the tag's
    `entries` raises OverflowError under the lock, and set_once_words lets it through (a request that could not be
    completed, not a busy state) - for words taken away and for words set."""

    def test_a_time_too_large_for_a_float(self):
        huge = ('{"%s": {"text": "huge", "written_at": 1%s}}' % (acting.RESET, "0" * 400)).encode("utf-8")
        requests = [acting.request("once-words", {"interruption_id": acting.RESET, "thread_id": acting.T1,
                                                  "text": None}, ident=1),
                    acting.request("once-words", {"interruption_id": acting.RESET, "thread_id": acting.T1,
                                                  "text": "Then run the tests, please."}, ident=2),
                    acting.request("once-words", {"interruption_id": acting.RESET}, ident=3)]
        self.run_both("acts", requests=requests, tune=acting.write_file("home/config/once-words.json", huge),
                      label="once-words over a time too large for a float")
        RECORD.append("oncewords: the bridge's once-words over a time too large for a float equal")
