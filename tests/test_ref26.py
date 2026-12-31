"""The published v0.6.26 Python is a single offline input, including in parallel workers."""
from pathlib import Path
import os
import re
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "scripts" / "build"
sys.path.insert(0, str(BUILD))


class PublishedTests(unittest.TestCase):
    def test_bytecode_folders_are_not_archive_members(self):
        import ref26
        with tempfile.TemporaryDirectory() as temp:
            folder = ref26.materialize(Path(temp))
            cache = folder / "src/codex_auto_resume/__pycache__"
            cache.mkdir()
            (cache / "config.cpython-313.pyc").write_bytes(b"disposable")
            self.assertEqual(ref26.materialize(Path(temp)), folder)
            self.assertEqual(len(ref26.file_names(folder)), ref26.MEMBERS)

    def test_an_unexpected_member_is_named(self):
        import ref26
        with tempfile.TemporaryDirectory() as temp:
            folder = ref26.materialize(Path(temp))
            (folder / "src/extra.pyc").write_bytes(b"outside the cache")
            with self.assertRaisesRegex(RuntimeError, "src/extra[.]pyc"):
                ref26.materialize(Path(temp))

    def test_the_two_editions_share_one_reviewed_copy(self):
        from rustdiff import advref, reference
        self.assertEqual(advref.trees(), (reference.package(), reference.package().parent / "advanced/src"))

    def test_a_warm_reference_does_not_stat_every_source_on_every_command(self):
        from rustdiff import reference
        source = reference.package()
        raw = reference.raw()
        original = Path.is_file
        calls = 0

        def counting(path):
            nonlocal calls
            if path.is_relative_to(source.parent) or path.is_relative_to(raw.parent):
                calls += 1
            return original(path)
        with mock.patch.object(Path, "is_file", counting):
            self.assertEqual(reference.package(), source)
        self.assertLess(calls, 5)
        # Simulate a sweep in the process-private overlay, never in the shared verified input.
        with tempfile.TemporaryDirectory() as temp:
            incomplete = Path(temp) / "src"
            incomplete.mkdir()
            with mock.patch.dict(reference._SPOKEN, {raw: incomplete}):
                recovered = reference.package()
                self.assertEqual((recovered / "codex_auto_resume/config.py").read_bytes(),
                                 (raw / "codex_auto_resume/config.py").read_bytes())

    def test_two_publishers_and_a_warm_reader(self):
        import ref26
        with tempfile.TemporaryDirectory() as temp:
            code = ("import ref26, sys; from pathlib import Path; "
                    "print(ref26.materialize(Path(sys.argv[1])).name)")
            with subprocess.Popen([sys.executable, "-B", "-c", code, temp], cwd=BUILD, stdout=subprocess.PIPE,
                                  creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0)) as child:
                folder = ref26.materialize(Path(temp))
                output, _ = child.communicate(timeout=120)
            self.assertEqual(child.returncode, 0)
            self.assertEqual(output.strip().decode(), folder.name)
            self.assertEqual(folder.name, ref26.COMMIT)
            self.assertEqual(sum(1 for _ in folder.rglob("*.py")), 398)
            with mock.patch.object(ref26, "_archive", side_effect=AssertionError):
                self.assertEqual(ref26.materialize(Path(temp)), folder)
            victim = folder / "advanced/src/codex_auto_resume_advanced/__init__.py"
            victim.write_bytes(victim.read_bytes() + b"# changed")
            with self.assertRaisesRegex(RuntimeError, "digest"):
                ref26.materialize(Path(temp))

    def test_a_missing_tag_stops_a_command_in_one_sentence(self):
        import ref26
        with tempfile.TemporaryDirectory() as temp:
            done = subprocess.run([sys.executable, "-B", "-c", "import ref26; ref26.published()"],
                                  cwd=BUILD, env=dict(os.environ, CAR_REF26_REPOSITORY=temp, PYTHONPATH="",
                                                     GIT_CEILING_DIRECTORIES=str(Path(temp).parent)),
                                  creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
                                  text=True, encoding="utf-8", capture_output=True, timeout=90)
            self.assertNotEqual(done.returncode, 0)
            self.assertEqual(done.stdout, "")
            self.assertEqual(len(done.stderr.splitlines()), 1)
            self.assertIn("git fetch origin tag v0.6.26", done.stderr)

    def test_missing_optional_installation_comparison_skips_only_locally(self):
        import ref26
        import test_rust_instfix as fixes
        with mock.patch.object(ref26, "_git", return_value=mock.Mock(returncode=1)), mock.patch.dict(os.environ):
            ref26._checked.cache_clear()
            self.addCleanup(ref26._checked.cache_clear)
            os.environ.pop("CI", None)
            with self.assertRaisesRegex(unittest.SkipTest, "^v0.6.26 is missing.*git fetch origin tag v0.6.26$"):
                fixes.tag_source()
            os.environ["CI"] = "1"
            with self.assertRaisesRegex(SystemExit, "git fetch origin tag v0.6.26"):
                fixes.tag_source()

    def test_live_evidence_help_is_offline_in_a_shallow_checkout(self):
        with tempfile.TemporaryDirectory() as temp:
            result = subprocess.run([sys.executable, "-B", "scripts/live_evidence.py", "--help"],
                                    cwd=ROOT, capture_output=True, text=True, encoding="utf-8", timeout=90,
                                    creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
                                    env=dict(os.environ, CAR_REF26_REPOSITORY=temp,
                                             GIT_CEILING_DIRECTORIES=str(Path(temp).parent)))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("--product-version", result.stdout)

    def test_missing_binaries_need_no_reference(self):
        from rustdiff import core, run
        import ref26
        with mock.patch.object(core, "missing", return_value=["car-harness"]), mock.patch.object(
                ref26, "reference_path", side_effect=AssertionError("premature activation")), mock.patch.object(
                sys, "path", sys.path[:]), mock.patch.dict(os.environ):
            self.assertEqual(run.main([]), 2)

    def test_no_checkout_no_reference_even_with_a_warm_cache(self):
        import ref26
        with tempfile.TemporaryDirectory() as temp:
            warm = ref26.published().parent
            with mock.patch.dict(os.environ, CAR_REF26_REPOSITORY=temp,
                                 GIT_CEILING_DIRECTORIES=str(Path(temp).parent)):
                with self.assertRaisesRegex(RuntimeError, "v0.6.26 is missing"):
                    ref26.materialize(warm)

    def test_a_swept_temp_folder_is_reacquired_before_the_next_reader(self):
        import ref26
        with tempfile.TemporaryDirectory() as parent:
            folder = Path(parent) / "cold"
            folder.mkdir()
            ref26._checked.cache_clear()
            self.addCleanup(ref26._checked.cache_clear)
            with mock.patch.object(ref26, "materialize", side_effect=[folder, Path(parent)]) as materialize:
                self.assertEqual(ref26.published(), folder)
                folder.rmdir()
                self.assertEqual(ref26.published(), Path(parent))
                self.assertEqual(materialize.call_count, 2)

    def test_raw_recovers_a_single_missing_member_but_rejects_edits(self):
        import ref26
        from rustdiff import reference
        with tempfile.TemporaryDirectory() as temp, mock.patch.object(tempfile, "gettempdir", return_value=temp):
            ref26._checked.cache_clear()
            self.addCleanup(ref26._checked.cache_clear)
            source = reference.raw(ref26.TAG)
            name = "codex_auto_resume/config.py"
            original = (source / name).read_bytes()
            (source / name).unlink()
            recovered = reference.raw(ref26.TAG)
            self.assertEqual((recovered / name).read_bytes(), original)
            (recovered / name).write_bytes(b"#" + original[1:])
            with self.assertRaisesRegex(RuntimeError, "digest"):
                reference.raw(ref26.TAG)

    def test_standard_rebuild_sees_only_verified_standard_inputs(self):
        import ref26
        import rust_edition_audit as audit
        ref26.published()
        with tempfile.TemporaryDirectory() as temp:
            work = Path(temp).resolve()  # A runner's TEMP is a short name, and the reference is handed on by its long one.
            (work / "tree/src/advanced").mkdir(parents=True)
            with mock.patch.object(audit.audit, "_git", return_value=b""), mock.patch.object(audit.tarfile, "open"), mock.patch.object(
                    audit.subprocess, "run", return_value=mock.Mock(returncode=0)) as run:
                audit.rebuild_standard(ROOT, work, "1.2.3")
            env = run.call_args.kwargs["env"]
            self.assertFalse("CAR_REF26_REPOSITORY" in env)
            with mock.patch.dict(os.environ, env, clear=True), mock.patch.object(ref26, "_git", side_effect=AssertionError):
                ref26._checked.cache_clear()
                self.addCleanup(ref26._checked.cache_clear)
                root = ref26.published()
                self.assertTrue(root.is_relative_to(work))
                self.assertFalse((root / "advanced").exists())
                self.assertTrue((root / "src/codex_auto_resume/config.py").is_file())
                (root / "src/codex_auto_resume/config.py").write_bytes(b"changed")
                ref26._checked.cache_clear()
                with self.assertRaisesRegex(RuntimeError, "digest"):
                    ref26.published()

    def test_a_bad_archive_never_becomes_visible(self):
        import ref26
        with tempfile.TemporaryDirectory() as temp, mock.patch.object(ref26, "_archive", return_value=b"broken"):
            with self.assertRaises(RuntimeError):
                ref26.materialize(Path(temp))
            self.assertFalse(any(path.is_dir() for path in Path(temp).iterdir()))


class RustFixtureTests(unittest.TestCase):
    def test_rust_contract_inputs_are_verbatim_excerpts_from_the_tag(self):
        import ref26
        tree = ref26.published()
        cases = [
            ("src/codex_auto_resume/l10n.py", "ENDONYMS = {", "\n}", "endonyms.txt"),
            ("advanced/src/codex_auto_resume_advanced/control/codexstart.py",
             '_WMI_CREATE = r"""', '"""', "codexstart.txt"),
        ]
        for source, start, end, name in cases:
            with self.subTest(source=source):
                original = (tree / source).read_text(encoding="utf-8")
                self.assertEqual(original.count(start), 1)
                first = original.index(start)
                last = original.index(end, first + len(start)) + len(end)
                fixture = ROOT / "tests/data/ref26" / name
                self.assertEqual(fixture.read_text(encoding="utf-8"), original[first:last] + "\n")
                crate = ("src/rust/crates/car-installer/src/contracts/language.rs" if name == "endonyms.txt"
                         else "src/advanced/rust/crates/car-adv/examples/advserve/worlds.rs")
                text = (ROOT / crate).read_text(encoding="utf-8")
                self.assertIn("tests/data/ref26/" + name, text)


class LaneTests(unittest.TestCase):
    def test_scans_use_the_published_packages_and_the_live_entry_point(self):
        import ref26
        import srcscan
        import codex_auto_resume
        root = ref26.published()
        package = root / "src/codex_auto_resume"
        self.assertEqual(Path(codex_auto_resume.__file__), package / "__init__.py")
        self.assertEqual(set(srcscan.package_files()), set(package.rglob("*.py")) | {ROOT / "src/auto_resume.py"})
        self.assertEqual(len(srcscan.package_files()), 250)
        self.assertEqual(set(srcscan.python_files(advanced=True)), set((root / "advanced/src").rglob("*.py")))
        self.assertEqual(len(srcscan.python_files(advanced=True)), 149)


    def test_reach_knows_the_tag_before_a_tool_temporarily_loads_it(self):
        from rustdiff import reach
        import ref26
        with mock.patch.object(reach, "install_unittest_hooks", side_effect=RuntimeError("before hooks")) as install:
            with mock.patch.object(sys, "path", [p for p in sys.path if ref26.COMMIT not in str(p)]):
                with self.assertRaisesRegex(RuntimeError, "before hooks"):
                    reach.worker("", "", [])
        recorder = install.call_args.args[0]
        module = ref26.published() / "src/codex_auto_resume/l10n.py"
        self.assertEqual(recorder._file(str(module)), ("product", "codex_auto_resume.l10n"))


    def test_workers_and_their_children_import_only_the_published_python(self):
        import ref26
        code = ("import codex_auto_resume as package; print(package.__file__); "
                "import codex_auto_resume_advanced as extra; print(extra.__file__)")
        with mock.patch.dict(os.environ, CODEX_AR_EDITION="advanced"), mock.patch.object(sys, "path", sys.path[:]):
            with mock.patch.dict(sys.modules):
                for name in ("codex_auto_resume", "codex_auto_resume_advanced"):
                    sys.modules.pop(name, None)
                ref26.reference_path()
                result = subprocess.run([sys.executable, "-c", code], capture_output=True,
                                        creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
                                        text=True, encoding="utf-8", check=True, cwd=ROOT, timeout=60)
                for name, path in zip(("codex_auto_resume", "codex_auto_resume_advanced"),
                                      result.stdout.splitlines(), strict=True):
                    self.assertTrue(Path(path).is_relative_to(ref26.published()))
                    self.assertEqual(Path(__import__(name).__file__), Path(path))

    def test_reach_counts_tag_functions_as_product_calls(self):
        from rustdiff import reach
        import ref26
        recorder = reach.Reach()
        recorder.add_reference(ref26.published())
        for name in ("src/codex_auto_resume/brand/__init__.py",
                     "advanced/src/codex_auto_resume_advanced/plug.py"):
            expected = ("product", name.split("src/")[1].replace("/__init__", "")[:-3].replace("/", "."))
            self.assertEqual(recorder._file(str(ref26.published() / name)), expected)


class ToolTests(unittest.TestCase):
    def test_data_only_folders_cannot_be_mistaken_for_reference_code(self):
        import ref26
        with tempfile.TemporaryDirectory() as folder:
            (Path(folder) / "codex_auto_resume/locales").mkdir(parents=True)
            with mock.patch.dict(sys.modules), mock.patch.object(sys, "path", [folder, str(BUILD)]):
                for key in list(sys.modules):
                    if key.partition(".")[0] == "codex_auto_resume":
                        del sys.modules[key]
                with ref26.tool_imports():
                    import codex_auto_resume
                    self.assertEqual(Path(codex_auto_resume.__file__), ref26.published() / "src/codex_auto_resume/__init__.py")


    def test_short_soak_jobs_check_out_the_reference(self):
        found = []
        for workflow in (ROOT / ".github/workflows").iterdir():
            if workflow.suffix not in (".yml", ".yaml"):
                continue
            body = workflow.read_text(encoding="utf-8").partition("\njobs:")[2]
            for job in re.split(r"(?m)^  (?=[\w-]+:)", body):
                steps = re.sub(r"(?m)^ *#.*$", "", job)
                launch = re.search(r"tests/(?:fastcheck\.py|rustdiff/soak\.py\b.*--short)", steps)
                if launch:
                    found.append(job.splitlines()[0])
                    with self.subTest(workflow=workflow.name, job=found[-1]):
                        checkout = steps[:launch.start()].rpartition("uses: actions/checkout@")[2]
                        self.assertIn("uses: actions/checkout@", steps[:launch.start()])
                        self.assertIn("fetch-depth: 0", checkout.split("\n      - ")[0])
        self.assertTrue(found)

    def test_implicit_soak_reports_the_tag_it_opened(self):
        from types import SimpleNamespace
        from rustdiff import reference, soak
        options = SimpleNamespace(engine="rust", reference=None, hours=1, slot_seconds=150, drain=60,
                                  fault=None, probe_file=None)
        with tempfile.TemporaryDirectory() as temp, mock.patch.object(reference, "raw", return_value=Path(temp)) as raw:
            with mock.patch.object(soak, "build_script", return_value=[]):
                run = soak.Soak(options)
            run.world = soak.World(Path(temp), "rust", Path(temp), None)
            run.origin = 0
            run.codex = SimpleNamespace(requests=[], deletes=0)
            with mock.patch.object(soak, "verdict_of", return_value={"memory": {}}), mock.patch.object(
                    soak.time, "monotonic", return_value=0), mock.patch.object(soak.time, "time", return_value=0):
                report = run.report([])
            raw.assert_called_once_with("v0.6.26")
            self.assertEqual(report, {
                "engine": "rust", "edition": "standard", "reference": "v0.6.26", "fault": None,
                "tray_light": False, "hours": 1, "slot_seconds": 150, "started_utc": "1970-01-01T00:00:00Z",
                "verdict": {"memory": {"first_recovery_answered_s": None}, "stopped_by_event": False,
                            "left_running": []},
                "child_processes_seen": [], "queue": {"continuations_sent": 0, "deletes": 0},
                "events": [], "samples": [], "log": [],
            })

    def test_the_daily_jobs_check_out_the_tag_the_probe_imports(self):
        workflow = (ROOT / ".github/workflows/codex-early.yml").read_text(encoding="utf-8")
        jobs = workflow.split("uses: actions/checkout@")[1:]
        self.assertEqual(len(jobs), 2)
        for job in jobs:
            self.assertIn("fetch-depth: 0", job.split("uses: actions/setup-python")[0])

    def test_tools_leave_the_callers_package_in_place_and_report_the_current_release(self):
        body = """
import sys
import codex_auto_resume as original
import live_evidence as tool
from unittest.mock import patch
with patch.object(tool, 'review') as review, patch.object(tool, 'report'):
    tool.main([])
    print(review.call_args.kwargs['product_version'])
print(tool.config.__file__)
import codex_auto_resume as after
assert after is original
"""
        import json
        import ref26
        child = subprocess.run([sys.executable, "-B", "-c", body], cwd=ROOT / "scripts", capture_output=True,
                               creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
                               env=dict(os.environ, PYTHONPATH=str(ROOT / "src")), timeout=90, text=True, encoding="utf-8")
        self.assertEqual(child.returncode, 0, child.stderr)
        version, source = child.stdout.splitlines()
        self.assertEqual(version, json.loads((ROOT / ".codex-plugin/plugin.json").read_text("utf-8"))["version"])
        self.assertEqual(Path(source), ref26.published() / "src/codex_auto_resume/config.py")


    def test_generators_and_artwork_use_the_same_code_as_the_reference(self):
        import ref26
        for script in ("l10n", "make_social", "make_brand"):
            with self.subTest(script=script):
                member = "l10n" if script == "l10n" else "brand"
                body = f"import {script}; print({script}.{member}.__file__)"
                child = subprocess.run([sys.executable, "-B", "-c", body], cwd=BUILD, capture_output=True,
                                       creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
                                       env=dict(os.environ, PYTHONPATH=str(ROOT / "src")), timeout=90)
                self.assertEqual(child.returncode, 0, child.stderr)
                actual = Path(os.fsdecode(child.stdout.strip()))
                package = ref26.published() / "src/codex_auto_resume"
                self.assertEqual(actual, package / ("l10n.py" if member == "l10n" else "brand/__init__.py"))
                standalone = subprocess.run([sys.executable, "-B", "-c",
                                             f"import sys, {script}; print(sys.modules['codex_auto_resume'].__file__)"],
                                            cwd=BUILD, capture_output=True, env=dict(os.environ, PYTHONPATH=""),
                                            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0), timeout=90)
                self.assertEqual(standalone.returncode, 0, standalone.stderr)
                self.assertEqual(Path(os.fsdecode(standalone.stdout.strip())), package / "__init__.py")


class OtherReaders(unittest.TestCase):
    def test_the_golden_home_still_records_the_current_release(self):
        import contextlib
        import json
        from rustdiff import bridgeworld
        fixture = mock.Mock()
        fixture.config.version.return_value = "the reference"
        seen = []
        def installation(*args, **kwargs):
            seen.append(fixture.config.version())
            return contextlib.nullcontext()
        fixture.pinned_installation = installation
        with tempfile.TemporaryDirectory() as temp, mock.patch.dict(sys.modules, make_screenshots=fixture):
            bridgeworld.installation(Path(temp))
        self.assertEqual(seen, [json.loads((ROOT / ".codex-plugin/plugin.json").read_text("utf-8"))["version"]])
        self.assertEqual(fixture.config.version(), "the reference")


    def test_advanced_report_fixtures_require_the_published_package_first(self):
        from rustdiff import advreport, reference
        import ref26
        with mock.patch.object(advreport, "_TESTS", {}), mock.patch.object(
                ref26, "published", side_effect=RuntimeError("missing tag")):
            with self.assertRaisesRegex(RuntimeError, "missing tag"):
                advreport.tests_folder(reference.STAND_IN)


    def test_the_installation_proofs_use_the_exact_unmodified_inputs(self):
        import ref26
        import test_rust_install as install
        import test_rust_instfix as fixes
        self.assertEqual(fixes.tag_source(), ref26.published() / "src")
        self.assertEqual(install.advanced_package(), ref26.published() / "advanced/src")

    def test_the_vocabulary_export_cannot_substitute_a_moved_tag(self):
        import ref26
        import vocab_export
        with mock.patch.object(vocab_export, "resolve", return_value="0" * 40), mock.patch.object(
                vocab_export, "extract", side_effect=AssertionError("used another commit")), mock.patch.object(
                ref26, "published", side_effect=RuntimeError("moved tag")):
            with self.assertRaisesRegex(RuntimeError, "moved tag"):
                vocab_export.export(ROOT, ref26.TAG, False)

    def test_runtime_inventory_includes_both_complete_packages(self):
        import runtime_keep
        import ref26
        root = ref26.published()
        inputs = {p for p in runtime_keep._shipped_files() if p.is_relative_to(root)}
        self.assertEqual(len(inputs), 398)
        self.assertEqual(inputs, set(root.rglob("*.py")))

    def test_generating_the_cli_reuses_the_verified_package(self):
        import ref26
        from rustdiff import gen_cli
        ref26.published()
        with mock.patch.object(subprocess, "run", wraps=subprocess.run) as calls:
            folder = gen_cli.tree(ref26.TAG)
        self.assertEqual((folder / "src/codex_auto_resume/cli.py").read_bytes(),
                         (ref26.published() / "src/codex_auto_resume/cli.py").read_bytes())
        self.assertTrue((folder / "scripts/plugin_setup.py").is_file())
        for call in calls.call_args_list:
            cmd = call.args[0]
            if "archive" in cmd:
                self.assertNotIn("src", cmd)
                self.assertNotIn("src/codex_auto_resume", cmd)
