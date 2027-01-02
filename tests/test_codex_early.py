"""No registry, account, real engine or GitHub in these checks."""
import base64
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import Mock, patch

from test_workflow_privilege import job, text

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
# The script brings the advanced package in from src/advanced/src. Where a run cannot import it, it cannot after this either.
_alone = importlib.util.find_spec("codex_auto_resume_advanced") is None
import codex_early as early


def leave():
    """Takes back the advanced package's folder alone: a module imported since has put folders of its own there."""
    if _alone:
        sys.path[:] = [path for path in sys.path if path != str(ROOT / "src/advanced/src")]
        for name in [name for name in sys.modules if name.partition(".")[0] == "codex_auto_resume_advanced"]:
            del sys.modules[name]


leave()

VERSION = "1.2.3"
TODAY = "2026-12-28"
HELP = "Usage: codex queue --thread ID\n  --message <TEXT>\n  --remote <URL>"


def report(**changes):
    facts = dict.fromkeys(early.OBSERVED) | early.BASE | changes
    return [{"version": VERSION, "runs": [facts, facts.copy()]}]


class Workflow(unittest.TestCase):
    def test_boundary(self):
        source = text("codex-early.yml")
        look, tell = (job(source, name) for name in ("look", "tell"))
        self.assertIn("\npermissions: {}\n", source)
        self.assertIn("cancel-in-progress: false", source)
        self.assertIn("workflow_dispatch:", source)
        self.assertIn("cron:", source)
        for part, runner, grant in [(look, "windows", "contents: read"), (tell, "windows", "issues: write")]:
            self.assertIn("runs-on: " + runner + "-latest", part)
            self.assertEqual(part.split("    permissions:\n")[1].split("    steps:")[0].strip(), grant)
            self.assertIn("persist-credentials: false", part)
            self.assertIn("ref: main", part)
            self.assertIn("timeout-minutes:", part)
        self.assertNotRegex(look, "secrets|github.token|GH_TOKEN")
        self.assertIn("needs.look.outputs", tell)
        self.assertNotRegex(tell, "download-artifact|npm|\\.py look")
        self.assertEqual(tell.count("run:"), 1)
        self.assertIn("python -I scripts/codex_early.py tell", tell)


class Filing(unittest.TestCase):
    def test_every_fact(self):
        for name, old in early.BASE.items():
            for new, outcome in [(old, "same"), (None, "not looked at"), ("gone", "gone"),
                                 ("changed", "changed")]:
                with self.subTest(name=name, new=new):
                    self.assertEqual(early.judge(dict(early.BASE, **{name: new}))[name], outcome)

    def test_hostile_even_after_good_results(self):
        for word in ["x"*5000, "[click](url)", "@someone", "<b>", 1, {}, [], True, "1.0\n"]:
            for field in ("version", "name", "value", "extra"):
                data = report(version="gone") + report()
                row = data[1]
                row["version"] = "2.0.0"
                if field == "name":
                    row["runs"][0][str(word)] = "gone"
                elif field == "value":
                    row["runs"][0]["version"] = word
                else:
                    row[field] = word
                with self.subTest(word=str(word)[:12], field=field), self.assertRaises(ValueError):
                    early.tell(json.dumps(data), Mock())
        for bad in ["{}", "[]"+" "*65536, '[{"version":"1","version":"2"}]', '[true]']:
            with self.assertRaises(ValueError):
                early.tell(bad, Mock())

    def test_group_repeat_day_and_later_version(self):
        api = Mock(return_value=[])
        data = report(version="changed", handshake="gone")
        issue = early.tell(json.dumps(data), api, TODAY)
        self.assertEqual(api.call_count, 2)
        self.assertIn("state=all", api.call_args_list[0].args[0])
        self.assertEqual(api.call_args.args, ("issues", issue))
        self.assertEqual(issue["body"].count("<!-- codex-early "), 2)
        self.assertIn(VERSION, issue["title"])
        data[0]["version"] = "1.2.4"
        for state in ("open", "closed"):
            api = Mock(return_value=[dict(issue, state=state, created_at=TODAY+"T01:02:03Z",
                                          user={"login": "github-actions[bot]"})])
            self.assertIsNone(early.tell(json.dumps(data), api, "2026-12-29"))
            self.assertIsNone(early.tell(json.dumps(report(schema="gone")), api, TODAY))
            self.assertEqual(api.call_count, 2)
            new = early.tell(json.dumps(report(schema="gone", version="changed")), api, "2026-12-29")
            self.assertEqual(new["body"].count("<!-- codex-early "), 1)

    def test_noise(self):
        data = report(version="changed")
        data[0]["runs"][1]["version"] = "gone"
        api = Mock()
        self.assertIsNone(early.tell(json.dumps(data), api))
        api.assert_not_called()
        for fault in [TimeoutError, PermissionError, OSError]:
            with patch.object(early, "measure", side_effect=fault), self.assertRaises(fault):
                early.look(VERSION, Mock(return_value=["fake"]))
            with self.assertRaises(fault):
                early.tell(json.dumps(report(handshake="gone")), Mock(side_effect=fault))


class Engine(unittest.TestCase):
    def test_login_required_is_unmeasured(self):
        with patch.object(early, "run", return_value=(1, "", "Please sign in to continue")):
            facts = self.read()
        self.assertTrue(all(value is None for value in facts.values()))
        self.assertIsNone(early.plan(report(**facts), [], TODAY))

    def test_rejected_initialization_never_counts_as_a_handshake(self):
        with tempfile.TemporaryDirectory() as folder:
            home = Path(folder)
            reply = {"id": 1, "result": {"codexHome": folder, "platformOs": "windows"}}
            self.assertEqual(early.initialized(reply, home), "ok")
            self.assertEqual(early.initialized(dict(reply, error=None), home), "changed")
            self.assertIsNone(early.initialized({"error": {"message": "Authentication required"}}, home))
            self.assertEqual(early.initialized({"result": []}, home), "changed")

    def fake(self, argv, args, home, timeout):
        self.assertEqual(argv, ["fake"])
        self.assertGreater(timeout, 0)
        if args[0] == "--version":
            self.homes.append(home)
            return 0, "codex-cli " + VERSION, ""
        if args[0] == "queue":
            return self.help
        if args[0] == "features":
            return 0, "plugin_hooks enabled", ""
        if args[1] == "generate-json-schema":
            if self.schema is None:
                return 2, "", ""
            (Path(args[-1]) / early.auto.SCHEMA_FILE).write_text(json.dumps(self.schema), encoding="utf-8")
            return 0, "", ""
        self.assertEqual(list(args), ["app-server", "--stdio"])
        if self.database:
            import sqlite3
            db = sqlite3.connect(home / "state_42.sqlite")
            db.execute("CREATE TABLE threads(id,source,thread_source,archived,history_mode,extra)")
            db.close()
            (home / "thread-writer-locks").mkdir()
        return 0, self.reply, ""

    def setUp(self):
        self.homes = []
        self.database = True
        self.help = 0, HELP, ""
        self.reply = "ok"
        self.schema = json.loads((ROOT / "src/advanced/tests/data/autocheck_schema.json").read_text("utf-8"))
        runner = patch.object(early, "run", self.fake)
        self.addCleanup(runner.stop)
        runner.start()

    def read(self):
        return early.look(VERSION, Mock(return_value=["fake"]))[0]["runs"][0]

    def test_fresh_and_storage(self):
        facts = self.read()
        self.assertEqual(len(set(self.homes)), 2)
        self.assertFalse(any(p.exists() for p in self.homes))
        self.assertEqual(facts["state.number"], 42)
        self.assertEqual(facts["state.journal"], "delete")
        self.assertEqual(facts["threads.rollout_path"], "gone")
        self.assertEqual(facts["threads.id"], "ok")
        self.assertIsNone(facts["history.number"])
        self.assertEqual(facts["locks"], "ok")
        self.database = False
        self.assertIsNone(self.read()["locks"])

    def test_contract(self):
        self.database = False
        facts = self.read()
        self.assertEqual(facts["help.message"], "ok")
        self.assertEqual(facts["handshake"], "ok")
        self.assertEqual(facts["thread/queue/add.input"], "ok")
        self.assertIsNone(early.plan(report(**facts), [], TODAY))
        self.help = 2, "", HELP
        self.reply = "changed"
        methods = self.schema["definitions"]["ClientRequest"]["oneOf"]
        methods[:] = [m for m in methods if "thread/queue/add" not in m["properties"]["method"]["enum"]]
        facts = self.read()
        self.assertEqual(facts["thread/queue/add"], "gone")
        self.assertEqual(facts["handshake"], "changed")
        self.assertEqual(facts["help.stream"], "stderr")
        self.assertEqual(facts["help.exit"], 2)
        self.help = 0, "The old --message option\n  --thread-id <ID>", ""
        self.schema = None
        facts = self.read()
        self.assertEqual(facts["help.message"], "gone")
        self.assertEqual(facts["help.thread"], "gone")
        self.assertEqual(facts["schema"], "gone")
        self.assertIsNone(facts["thread/queue/add"])


class Packages(unittest.TestCase):
    def test_integrity(self):
        data = io.BytesIO()
        with tarfile.open(fileobj=data, mode="w:gz") as tar:
            info = tarfile.TarInfo("package/vendor/x86_64-pc-windows-msvc/codex/codex.exe")
            info.size = 2
            tar.addfile(info, io.BytesIO(b"MZ"))
        blob = data.getvalue()
        digest = "sha512-" + base64.b64encode(hashlib.sha512(blob).digest()).decode()
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(early.unpack(blob, digest, Path(tmp)).read_bytes(), b"MZ")
            for bad in [blob[:-1], b"bad"]:
                with self.assertRaises(ValueError):
                    early.unpack(bad, digest, Path(tmp))

    def test_the_program_is_found_in_each_folder_it_was_shipped_in(self):
        vendor = "package/vendor/x86_64-pc-windows-msvc/"

        def packed(*names):
            data = io.BytesIO()
            with tarfile.open(fileobj=data, mode="w:gz") as tar:
                for name in names:
                    info = tarfile.TarInfo(vendor + name)
                    info.size = 2
                    tar.addfile(info, io.BytesIO(b"MZ"))
            blob = data.getvalue()
            return blob, "sha512-" + base64.b64encode(hashlib.sha512(blob).digest()).decode()

        beside = ["bin/codex-code-mode-host.exe", "codex-resources/codex-command-runner.exe", "codex-path/rg.exe"]
        with tempfile.TemporaryDirectory() as tmp:
            for place in ["codex.exe", "codex/codex.exe", "bin/codex.exe"]:
                with self.subTest(place):
                    self.assertEqual(early.unpack(*packed(*beside, place), Path(tmp)).name, "codex.exe")
            with self.assertRaisesRegex(ValueError, "no Windows executable"):
                early.unpack(*packed(*beside, "codex-resources/codex.exe"), Path(tmp))

    def test_tags(self):
        index = {"dist-tags": {"latest": VERSION, "alpha": "2.0.0-alpha.9"},
                 "versions": {v: {} for v in [VERSION, "2.0.0-alpha.9", "2.0.0-alpha.10", "3.0.0-linux"]}}
        self.assertEqual(early.versions(index), [VERSION, "2.0.0-alpha.10"])


class Processes(unittest.TestCase):
    def setUp(self):
        self.addCleanup(leave)
        if _alone:
            sys.path.append(str(ROOT / "src/advanced/src"))

    def test_clean_home(self):
        with tempfile.TemporaryDirectory() as folder, patch.dict(os.environ, GH_TOKEN="private"):
            root = Path(folder)
            env = early.environment(root / ".codex")
            for key in ("CODEX_HOME", "USERPROFILE", "HOME", "LOCALAPPDATA", "APPDATA"):
                self.assertTrue(Path(env[key]).is_relative_to(root))
            self.assertNotIn("GH_TOKEN", env)

    @unittest.skipUnless(os.name == "nt", "Windows job")
    def test_only_initialize_and_timeout(self):
        code = """
import json, os, sys
request = json.loads(input())
assert request['method'] == 'initialize'
assert request['params']['capabilities']['experimentalApi']
print(json.dumps({'id':request['id'], 'result':{'platformOs':'windows','codexHome':os.environ['CODEX_HOME']}}), flush=True)
assert json.loads(input()) == {'method':'initialized'}
assert not sys.stdin.read()
"""
        with tempfile.TemporaryDirectory() as folder:
            home = Path(folder) / ".codex"
            home.mkdir()
            argv = [sys.executable, "-I", "-c"]
            result = early.run(argv + [code], ["app-server", "--stdio"], home, 8)
            self.assertEqual(result, (0, "ok", ""))
            with self.assertRaises(subprocess.TimeoutExpired):
                early.run(argv + ["import time; time.sleep(10)"], ["--version"], home, .2)

    @unittest.skipUnless(os.name == "nt", "a file in use cannot be removed on Windows")
    def test_a_program_still_held_after_the_look_ends_nothing(self):
        # A scanner or the program's own end keeps the file open for a moment: the runner's folder goes with the runner.
        with tempfile.TemporaryDirectory() as folder, patch.dict(os.environ, RUNNER_TEMP=folder), \
                patch.object(early, "measure", return_value={"version": "ok"}):
            held = []

            def get(_version, root):
                held.append(open(root / "codex.exe", "wb"))
                return ["fake"]
            try:
                self.assertEqual(early.look(VERSION, get), [{"version": VERSION, "runs": [{"version": "ok"}] * 2}])
            finally:
                for each in held:
                    each.close()

    def test_package_alias(self):
        native = VERSION + "-win32-x64"
        package = {"name": early.PACKAGE, "version": VERSION, "optionalDependencies": {
            early.NATIVE: "npm:" + early.PACKAGE + "@" + native}}
        platform = {"name": early.PACKAGE, "version": native, "dist": {"tarball": early.REGISTRY + "a.tgz",
                                                                      "integrity": "sha512-abc"}}
        with patch.object(early, "fetch", side_effect=[json.dumps(package), json.dumps(platform), b"blob"]), \
                patch.object(early, "unpack", return_value="fake") as unpack:
            self.assertEqual(early.download(VERSION, ROOT), ["fake"])
            unpack.assert_called_once_with(b"blob", "sha512-abc", ROOT)

    def test_duplicate_keys_and_wrong_value_domain(self):
        raw = json.dumps(report(version="changed"))
        for bad in [raw.replace('"version": "changed"', '"version":"ok","version":"changed"'),
                    raw.replace('"help.exit": 0', '"help.exit": false'),
                    raw.replace('"locks": null', '"locks": "changed"'),
                    raw.replace('"threads.id": "ok"', '"threads.id": "changed"')]:
            with self.assertRaises(ValueError):
                early.validate(bad)

    def test_evidence(self):
        record = json.loads((ROOT / early.PIN["evidence"]).read_text("utf-8"))
        self.assertEqual(record["verdict"], "PASS")
        self.assertEqual(record["codex_version"], "codex-cli " + early.PIN["version"])



class MoreFacts(unittest.TestCase):
    def test_storage_generations_and_columns(self):
        import sqlite3
        with tempfile.TemporaryDirectory() as folder:
            home = Path(folder)
            (home / "queue_2.sqlite").write_bytes(b"old")
            for role, filename in [("history", "thread_history_3.sqlite"), ("queue", "queue_10.sqlite")]:
                db = sqlite3.connect(home / filename)
                for name, columns in early.TABLES[role].items():
                    db.execute("CREATE TABLE " + name + "(" + ",".join(sorted(columns)) + ",extra)")
                db.execute("PRAGMA journal_mode=wal")
                db.close()
            facts = dict.fromkeys(early.KEYS)
            early.storage(facts, home)
            self.assertEqual(facts["queue.number"], 10)
            self.assertEqual(facts["history.journal"], "wal")
            self.assertEqual(facts["thread_items.rollout_ordinal"], "ok")
            self.assertNotIn("thread_turns.rollout_end_byte_offset", facts)
            self.assertIsNone(early.plan(report(**facts), [], TODAY))
            db = sqlite3.connect(home / "queue_10.sqlite")
            db.execute("DROP TABLE queued_items")
            db.close()
            facts = dict.fromkeys(early.KEYS)
            early.storage(facts, home)
            self.assertEqual(facts["queued_items"], "gone")
            self.assertIsNone(facts["queued_items.id"])

    def test_schema_addition_and_removal(self):
        engine = Engine()
        engine.setUp()
        self.addCleanup(engine.doCleanups)
        engine.database = False
        client = engine.schema["definitions"]["ClientRequest"]["oneOf"]
        client.append({"properties": {"method": {"enum": ["new/method"]}}})
        self.assertIsNone(early.plan(report(**engine.read()), [], TODAY))
        entry = next(m for m in client if m["properties"]["method"]["enum"] == ["thread/queue/add"])
        entry["properties"]["params"] = {"properties": {"threadId": {}, "extra": {}}}
        self.assertEqual(engine.read()["thread/queue/add.input"], "gone")

    def test_history_and_batch_limit(self):
        first = report(version="gone")
        second = report(schema="gone")
        second[0]["version"] = "2.0.0"
        issue = early.plan(first, [], TODAY)
        prior = dict(issue, user={"login": "github-actions[bot]"}, created_at="2026-01-01T00:00:00Z")
        page = [{"user": {"login": "someone"}}] * 100
        api = Mock(side_effect=[page, [prior], {}])
        result = early.tell(json.dumps(first + second), api, TODAY)
        self.assertIn("2.0.0", result["title"])
        self.assertEqual(api.call_count, 3)
        with self.assertRaises(ValueError):
            early.tell(json.dumps(first), Mock(return_value=page), TODAY)

    def test_forms_and_fallback(self):
        engine = Engine()
        engine.setUp()
        self.addCleanup(engine.doCleanups)
        def changed(argv, args, home, timeout):
            if args[0] == "--version":
                return 0, "engine v1", ""
            if "--experimental" in args:
                return 2, "", ""
            return engine.fake(argv, args, home, timeout)
        with patch.object(early, "run", changed):
            facts = engine.read()
        self.assertEqual(facts["version"], "changed")
        self.assertEqual(facts["schema"], "ok")

    def test_non_version_and_untrusted_registry(self):
        for value in ("latest", "0.1.2\n", " 0.0.1", "0.0.1@foo", "01.2.3"):
            with self.subTest(value=value), self.assertRaises(ValueError):
                early.look(value, Mock(side_effect=AssertionError))
        with self.assertRaises(ValueError):
            early.fetch("https://example.invalid/", 100)

