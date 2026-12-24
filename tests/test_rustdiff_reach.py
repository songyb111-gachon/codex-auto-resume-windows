"""tests/rustdiff/reach.py (Stage 0 of the Rust-centred tests) and rust_lanes.py's --reach.

The recorder is run for real - sys.monitoring over a planted product package and a planted route - on planted tests: one that
only calls a routed entry, one that only runs the product's Python, one that does both, one that touches neither, one whose
class fixture runs the product's Python, one that only imports a product module whose body calls a function of its own, one
that only meets a module's own __getattr__, and a skipped one. Each must come out in its class. Then: a Rust program is told by its folder and by its bytes, a Python child
that names the product is the product's Python; and without --reach, rust_lanes runs exactly what it ran before (the same
workers, command lines and environment), while with it the worker's command after `--` is test_parts' own, word for word.
"""
from __future__ import annotations

import importlib.util
import io
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tempfile
import types
import unittest
import unittest.mock

ROOT = Path(__file__).resolve().parents[1]


def _load(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


reach = _load("reach_under_test", ROOT / "tests" / "rustdiff" / "reach.py")
MONITORING = hasattr(sys, "monitoring") and any(sys.monitoring.get_tool(tool) is None for tool in (3, 4))


class ClassTests(unittest.TestCase):
    def test_each_class_is_what_was_reached(self):
        self.assertEqual(reach.classify({"rust": {"stub:bridge status": 1}}), "RUST")
        self.assertEqual(reach.classify({"rust": {"engine:tick": 2}, "python": {"codex_auto_resume.store:Store.claim": 1}}),
                         "MIXED")
        self.assertEqual(reach.classify({"python": {"codex_auto_resume.failures:classify": 3}}), "PYTHON")
        self.assertEqual(reach.classify({"children": {"python:-m codex_auto_resume.cli": 1}}), "PYTHON")
        self.assertEqual(reach.classify({"host": {"plan:layout_kept": 1}, "processes": {"csc.exe": 1}}), "CORE-INDEPENDENT")
        self.assertEqual(reach.classify(reach._evidence()), "CORE-INDEPENDENT")

    def test_a_test_ids_owners_are_its_own_its_class_and_its_module(self):
        self.assertEqual(reach.owner_of("test_x.C.test_a"), ("test_x.C.test_a", "class:test_x.C", "module:test_x"))
        self.assertEqual(reach.owner_of("test_x.C.test_a (case=1)"), ("test_x.C.test_a", "class:test_x.C", "module:test_x"))
        self.assertEqual(reach.owner_of("setUpClass (test_x.C)"), (None, "class:test_x.C", "module:test_x"))
        self.assertEqual(reach.owner_of("setUpModule (test_x)"), (None, None, "module:test_x"))

    def test_the_routes_are_the_shims_and_the_proxies_functions(self):
        # each route names a function that is there, under the name the recorder matches (its file, its qualified name)
        for (file, name), (side, label, local) in reach.ROUTES.items():
            with self.subTest(route=(file, name)):
                path = ROOT / "tests" / "rustdiff" / file
                text = path.read_text(encoding="utf-8")
                owner, _, function = name.rpartition(".")
                self.assertRegex(text, r"(?m)^\s*def %s\(" % re.escape(function))
                if owner:
                    self.assertRegex(text, r"(?m)^class %s\b" % re.escape(owner))
                self.assertRegex(text, r"(?m)^\s*def %s\([^)]*\b%s\b" % (re.escape(function), re.escape(local)))
                self.assertIn(side, ("rust", "host"))
        # the C# host is not the Rust core
        self.assertEqual({label for side, label, _ in reach.ROUTES.values() if side == "host"}, {"plan", "host"})


PRODUCT = '''def helper(x):
    return x * 2


def work(x):
    return helper(x) + 1


VALUE = helper(3)


def __getattr__(name):
    raise AttributeError(name)
'''
OTHER = '''def other():
    return 1
'''
SHIM = '''def run_stub(argv, stdin=b""):
    return len(argv)
'''


@unittest.skipUnless(MONITORING, "sys.monitoring (Python 3.12+) with a free tool id")
class RecorderTests(unittest.TestCase):
    """The recorder over a planted tree: product = <root>/src, a route = <root>/tests/rustdiff/shim.py's run_stub."""

    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="car-reach-test-"))
        self.addCleanup(shutil.rmtree, self.root, True)
        (self.root / "src" / "codex_auto_resume").mkdir(parents=True)
        (self.root / "tests" / "rustdiff").mkdir(parents=True)
        (self.root / "elsewhere").mkdir()
        (self.root / "src" / "codex_auto_resume" / "plantprod.py").write_text(PRODUCT, encoding="utf-8")
        (self.root / "elsewhere" / "plantother.py").write_text(OTHER, encoding="utf-8")
        (self.root / "tests" / "rustdiff" / "shim.py").write_text(SHIM, encoding="utf-8")
        self.names = []

    def load(self, folder, file):
        name = "car_reach_planted_%s_%d" % (Path(file).stem, id(self))
        self.names.append(name)
        self.addCleanup(sys.modules.pop, name, None)
        return _load(name, self.root / folder / file)

    def recorder(self, **options):
        found = reach.Reach(root=self.root, rust_targets=["target"], tests=["elsewhere"],
                            routes={("shim.py", "run_stub"): ("rust", "stub", "argv")}, **options)
        return found

    def run_planted(self, recorder):
        """The planted tests, run as a suite under the recorder's unittest hooks; their outcomes."""
        shim = self.load("tests/rustdiff", "shim.py")
        other = self.load("elsewhere", "plantother.py")
        test = self
        product = {}

        def prod():
            if "module" not in product:
                product["module"] = test.load("src/codex_auto_resume", "plantprod.py")
            return product["module"]

        class Planted(unittest.TestCase):
            def test_a_routed_entry_only(self):
                self.assertEqual(shim.run_stub(["bridge", "status", "--json"]), 3)

            def test_the_products_python_only(self):
                self.assertEqual(prod().work(1), 3)

            def test_both(self):
                shim.run_stub(["cli", "install"])
                prod().work(2)

            def test_neither(self):
                self.assertEqual(other.other(), 1)

            def test_skipped(self):
                self.skipTest("planted")

        class Fixtured(unittest.TestCase):
            @classmethod
            def setUpClass(cls):
                prod().helper(5)

            def test_no_call_of_its_own(self):
                self.assertTrue(True)

        class Importing(unittest.TestCase):
            def test_a_modules_getattr_alone(self):
                self.assertIsNone(getattr(prod(), "nothing_here", None))

            def test_an_import_alone(self):
                product.pop("module", None)
                test.load("src/codex_auto_resume", "plantprod.py")

        suite = unittest.TestSuite()
        loader = unittest.TestLoader()
        for case in (Planted, Fixtured, Importing):
            suite.addTests(loader.loadTestsFromTestCase(case))
        ids = [each.id() for each in suite]          # a suite lets go of each test once it ran
        undo = reach.install_unittest_hooks(recorder)
        recorder.start()
        try:
            result = unittest.TextTestRunner(stream=io.StringIO(), verbosity=0).run(suite)
        finally:
            recorder.stop()
            undo()
        outcomes = dict.fromkeys(ids, "pass")
        for each, _ in result.skipped:
            outcomes[each.id()] = "skip"
        for each, _ in result.failures + result.errors:
            outcomes[each.id()] = "fail"
        self.assertEqual(result.testsRun, 8)
        self.assertTrue(result.wasSuccessful(), result.failures + result.errors)
        return outcomes

    def classes(self, recorder, outcomes):
        document = reach.part_document([recorder.document()], outcomes, "planted", None, [])
        return {test_id.rsplit(".", 1)[-1]: entry for test_id, entry in document["tests"].items()}, document

    def test_each_planted_test_comes_out_in_its_class(self):
        recorder = self.recorder()
        found, document = self.classes(recorder, self.run_planted(recorder))
        self.assertEqual({name: entry["class"] for name, entry in found.items()}, {
            "test_a_routed_entry_only": "RUST", "test_the_products_python_only": "PYTHON", "test_both": "MIXED",
            "test_neither": "CORE-INDEPENDENT", "test_skipped": "SKIPPED", "test_no_call_of_its_own": "PYTHON",
            "test_an_import_alone": "CORE-INDEPENDENT", "test_a_modules_getattr_alone": "CORE-INDEPENDENT"})
        self.assertEqual(found["test_a_routed_entry_only"]["rust"], {"stub:bridge status": 1})
        self.assertEqual(found["test_both"]["rust"], {"stub:cli install": 1})
        names = document["functions"]
        python = {names[int(key)]: count for key, count in found["test_the_products_python_only"]["python"].items()}
        self.assertEqual(python, {"codex_auto_resume.plantprod:work": 1, "codex_auto_resume.plantprod:helper": 1})
        # the class fixture's call is its tests', and says it came from there
        self.assertEqual(found["test_no_call_of_its_own"]["fixtures"][0].split(".")[-1], "Fixtured")
        # what a module's body ran as it was imported is no test's
        imported = [key for key in document["unowned"] if key == "import:codex_auto_resume.plantprod"]
        self.assertEqual(imported, ["import:codex_auto_resume.plantprod"])
        self.assertEqual(document["counts"], {"RUST": 1, "MIXED": 1, "PYTHON": 2, "CORE-INDEPENDENT": 3, "SKIPPED": 1})

    def test_with_no_python_recorded_a_mixed_test_is_rust_and_a_python_one_independent(self):
        # the reach's own fault switch (its mutation check): the verdicts must move
        with unittest.mock.patch.dict(os.environ, {"CAR_REACH_MUTATE": "no-python"}):
            recorder = self.recorder()
        found, _ = self.classes(recorder, self.run_planted(recorder))
        self.assertEqual(found["test_both"]["class"], "RUST")
        self.assertEqual(found["test_the_products_python_only"]["class"], "CORE-INDEPENDENT")
        self.assertEqual(found["test_a_routed_entry_only"]["class"], "RUST")

    def test_a_rust_program_is_told_by_its_folder_and_by_its_bytes(self):
        recorder = self.recorder()
        built = self.root / "target" / "release"
        built.mkdir(parents=True)
        (built / "car-thing.exe").write_bytes(b"MZ rust program bytes")
        copy = self.root / "elsewhere" / "installed.exe"
        copy.write_bytes(b"MZ rust program bytes")
        other = self.root / "elsewhere" / "other.exe"
        other.write_bytes(b"MZ a C# program, same size")
        self.assertTrue(recorder.is_rust(built / "car-thing.exe"))
        self.assertTrue(recorder.is_rust(copy))
        self.assertFalse(recorder.is_rust(other))
        recorder.active = True
        recorder.begin("t")
        recorder.audit("subprocess.Popen", (None, [str(copy), "install", "--home", "x"], None, None))
        recorder.audit("subprocess.Popen", (None, '"%s" -m codex_auto_resume.cli status' % sys.executable, None, None))
        recorder.audit("subprocess.Popen", (None, [str(other)], None, None))
        recorder.audit("subprocess.Popen", (None, [sys.executable, "-c", "print(1)"], None, None))
        recorder.end()
        record = recorder.records["t"]
        self.assertEqual(record["rust"], {"exe:installed.exe install": 1})
        self.assertEqual(record["children"], {"python:-m codex_auto_resume.cli": 1})
        self.assertEqual(sorted(record["processes"]), sorted({"other.exe", Path(sys.executable).name.lower()}))
        self.assertEqual(reach.classify(record), "MIXED")


class MergeTests(unittest.TestCase):
    def test_the_merge_reads_every_part_and_writes_the_tables(self):
        documents = []
        for lane, test_id, evidence in (("standard", "test_a.C.test_x", {"rust": {"stub:bridge status": 2}}),
                                        ("standard", "test_b.C.test_y", {"python": {"codex_auto_resume.store:Store.claim": 1}}),
                                        ("advanced", "test_a.C.test_x", {"rust": {"engine:tick": 1},
                                                                          "python": {"codex_auto_resume.store:Store.claim": 4}})):
            records = {test_id: dict(reach._evidence(), **evidence)}
            documents.append(reach.part_document([{"records": records}], {test_id: "pass"}, lane, "1/7",
                                                 ["tests/%s.py" % test_id.split(".")[0]]))
        with tempfile.TemporaryDirectory() as scratch:
            for index, document in enumerate(documents):
                folder = Path(scratch) / ("rust-outcomes-%d" % index)
                folder.mkdir()
                reach.write_part(str(folder / "reach.json"), document)
                (folder / "outcomes.json").write_text(json.dumps({"outcomes": {}}), encoding="utf-8")
            out = Path(scratch) / "REACH.md"
            with unittest.mock.patch("sys.stdout", io.StringIO()):
                self.assertEqual(reach.main(["--merge", scratch, "--out", str(out)]), 0)
            text = out.read_text(encoding="utf-8")
        self.assertIn("| standard | 2 | 2 | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 |", text)
        self.assertIn("| advanced | 1 | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 |", text)
        self.assertIn("| `codex_auto_resume.store` | 1 | 1 |", text)
        self.assertIn("| `test_b.C.test_y` | PYTHON | pass |", text.replace("| standard ", ""))


lanes = _load("rust_lanes_for_reach", ROOT / "tests" / "rustdiff" / "rust_lanes.py")


class _Child:
    def __init__(self, argv, **options):
        _Child.seen.append((list(argv), dict(options.get("env") or {})))
        self.stdout = io.BytesIO(b"")

    def wait(self):
        return 0


class LaneTests(unittest.TestCase):
    """--reach off changes nothing; on, the worker is test_parts' own under the recorder."""

    def setUp(self):
        self.tp = lanes.parts_module()
        self.lanes_table = self.tp.LANES
        self.addCleanup(setattr, self.tp, "LANES", self.lanes_table)
        _Child.seen = []

    def test_without_reach_a_part_runs_test_parts_own_run_part(self):
        original, seen = self.tp.run_part, {}

        def main(argv):
            seen["run_part"] = self.tp.run_part
            record = argv[argv.index("--outcomes") + 1]
            Path(record).write_text(json.dumps({"files": [], "outcomes": {}}), encoding="utf-8")
            return 0

        with unittest.mock.patch.object(self.tp, "main", main), unittest.mock.patch.dict(os.environ, {}):
            self.assertEqual(lanes.run_lane("standard", (1, 7), [], None, []), 0)
        self.assertIs(seen["run_part"], original)
        self.assertIs(self.tp.run_part, original)

    def test_with_reach_a_part_runs_the_reach_worker_and_writes_its_document(self):
        original, seen = self.tp.run_part, {}

        def main(argv):
            seen["run_part"] = self.tp.run_part
            record = argv[argv.index("--outcomes") + 1]
            Path(record).write_text(json.dumps({"files": ["tests/test_a.py"], "outcomes": {"test_a.C.test_x": "pass"}}),
                                    encoding="utf-8")
            return 0

        with tempfile.TemporaryDirectory() as scratch:
            out = Path(scratch) / "reach.json"
            with unittest.mock.patch.object(self.tp, "main", main), unittest.mock.patch.object(self.tp, "say"), \
                    unittest.mock.patch.dict(os.environ, {}):
                self.assertEqual(lanes.run_lane("standard", (1, 7), [], None, [], str(out)), 0)
            document = json.loads(out.read_text(encoding="utf-8"))
        self.assertEqual(seen["run_part"].func, original)
        self.assertIn("worker", seen["run_part"].keywords)
        self.assertIs(self.tp.run_part, original)
        self.assertEqual(document["tests"]["test_a.C.test_x"]["class"], "CORE-INDEPENDENT")
        self.assertEqual(document["lane"], "standard")
        self.assertEqual(document["part"], "1/7")

    def test_the_reach_workers_command_after_its_separator_is_test_parts_own_and_so_is_its_environment(self):
        # test_parts and rust_lanes start their workers by the one subprocess module's Popen
        self.assertIs(self.tp.subprocess, lanes.subprocess)
        with tempfile.TemporaryDirectory() as scratch, \
                unittest.mock.patch.object(lanes.subprocess, "Popen", _Child), \
                unittest.mock.patch.object(self.tp, "write_out"):
            self.tp.run_worker("tests", ["test_a.py", "test_b.py"], self.tp.STANDARD, True)
            kept = []
            lanes.reach_worker(self.tp, Path(scratch), kept)("tests", ["test_a.py", "test_b.py"], self.tp.STANDARD, True)
        (own, own_env), (mine, mine_env) = _Child.seen
        separator = mine.index("--")
        self.assertEqual(mine[:separator], [own[0], str(lanes.REACH), "--worker", str(Path(scratch) / "worker-0.json")])
        report = own.index("--report") + 1
        self.assertEqual(mine[separator + 1:][:report - 1] + mine[separator + 1:][report:], own[1:report] + own[report + 1:])
        self.assertEqual(mine_env, own_env)

    def test_the_variable_is_reachs_default_and_no_test_sees_it(self):
        with unittest.mock.patch.dict(os.environ, {reach.VARIABLE: "x.json"}), \
                unittest.mock.patch.object(lanes, "run_lane", return_value=0) as run:
            self.assertEqual(lanes.main(["--lane", "standard", "--part", "1/7"]), 0)
            self.assertNotIn(reach.VARIABLE, os.environ)
        self.assertEqual(run.call_args.args[-1], "x.json")
        with unittest.mock.patch.dict(os.environ, {}), \
                unittest.mock.patch.object(lanes, "run_lane", return_value=0) as run:
            os.environ.pop(reach.VARIABLE, None)
            lanes.main(["--lane", "standard", "--part", "1/7"])
        self.assertIsNone(run.call_args.args[-1])

    def test_the_proxys_reference_lane_runs_as_it_did_and_its_rust_lane_under_the_recorder(self):
        calls = []

        def script_command(path, *arguments, **options):
            calls.append((str(path), arguments, options))
            return ["python", str(path), *arguments]

        def lane(files, proxied, scratch_, debug):
            ledger.refpython.script_command(ROOT / "scripts" / "test_parts.py", "--worker", "src/advanced/tests", "--report",
                                            "r.json", *files, paths=["p"], which=None)
            return {"outcomes": {"test_advanced_x.C.test_y": "pass"}}, {}

        ledger = types.SimpleNamespace(_lane=lane, refpython=types.SimpleNamespace(script_command=script_command),
                                       _outcomes=lambda report: dict(report["outcomes"]))
        workers, outcomes = [], {}
        with tempfile.TemporaryDirectory() as scratch:
            undo = lanes.proxy_reach(ledger, Path(scratch), workers, outcomes)
            ledger._lane(["test_advanced_x.py"], False, scratch, False)
            ledger._lane(["test_advanced_x.py"], True, scratch, False)
            undo()
        self.assertIs(ledger._lane, lane)
        self.assertIs(ledger.refpython.script_command, script_command)
        (python_path, python_arguments, python_options), (rust_path, rust_arguments, rust_options) = calls
        self.assertTrue(python_path.endswith("test_parts.py"))
        self.assertEqual(python_arguments[0], "--worker")
        self.assertEqual(rust_path, str(lanes.REACH))
        separator = rust_arguments.index("--")
        self.assertEqual(rust_arguments[:1], ("--worker",))
        self.assertTrue(str(rust_arguments[separator + 1]).endswith("test_parts.py"))
        self.assertEqual(rust_arguments[separator + 2:], python_arguments)
        self.assertEqual(rust_options, python_options)
        self.assertEqual(outcomes, {"test_advanced_x.C.test_y": "pass"})
        self.assertEqual(len(workers), 1)


class WorkflowTests(unittest.TestCase):
    def test_rust_yml_names_the_reach_of_each_lane_and_keeps_it_with_the_outcomes(self):
        text = (ROOT / ".github" / "workflows" / "rust.yml").read_text(encoding="utf-8")
        self.assertIn("          CODEX_AR_REACH: ${{ runner.temp }}/reach.json\n", text)
        self.assertIn("          CODEX_AR_REACH: ${{ runner.temp }}/reach-proxy.json\n", text)
        self.assertIn("          CODEX_AR_REACH: ${{ runner.temp }}/reach-page-standard.json\n", text)
        for name, files in (("rust-outcomes-", ("reach.json",)), ("rust-proxy-", ("reach-proxy.json",
                                                                                   "reach-page-standard.json"))):
            kept = text[text.index("          name: " + name):]
            kept = kept[:kept.index("retention-days")]
            for file in files:
                with self.subTest(artifact=name, file=file):
                    self.assertIn("${{ runner.temp }}/%s\n" % file, kept)


if __name__ == "__main__":
    unittest.main()
