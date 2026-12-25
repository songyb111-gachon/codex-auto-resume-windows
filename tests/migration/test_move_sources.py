"""Isolated tests for the migration's path-only proof and path rules."""
from contextlib import redirect_stdout
import io
import unittest
import json
import subprocess
import sys
import tempfile
from pathlib import Path
from unittest import mock

from build_layout import Rules, destination, output_ignore, python_climbs
import source_layout_move as move_sources
from selection_roots import Module, SHELL_ROOT, Tree, resolve_inventory
from source_layout_move import (COMPAT, authenticated, digest, new_path, old_path,
                          path_inventory, path_only, path_rewrite, rewrite_text, revision_path, format_workspaces,
                          read_digest, read_set_matches, same_reads_ast, released_gate_source, repository_enumeration)
from frozen_gate import judge_baseline


class BuildMoveTests(unittest.TestCase):
    files = {"build/setup/Setup.cs", "build/install/install.ps1", "build/rust_install/install.ps1",
             "build/make_release.py", "build/l10n/ko.basis.json", "build/community_check.py", "build/make_gui.ps1"}

    def test_tracks_sources_separately_from_outputs_and_published_paths(self):
        rules = Rules(self.files)
        text = ('python build/make_release.py --output build/dist\r\n'
                'ROOT / "build" / "install" / "install.ps1"\r\n'
                'scripts/bootstrap.ps1 scripts/release.json payload/install/install.ps1\r\n')
        expected = text.replace('build/make_release.py', 'scripts/build/make_release.py')
        expected = expected.replace('"build" / "install"', '"src" / "setup" / "python"')
        self.assertEqual(rules.rewrite("tests/example.py", text), expected)
        self.assertEqual(destination("build/l10n/ko.basis.json"), "scripts/build/l10n/ko.basis.json")

    def test_installers_and_old_tag_blobs_keep_their_bytes_and_spelling(self):
        rules = Rules(self.files)
        text = 'echo build/install/install.ps1\r\n'
        self.assertEqual(rules.rewrite("build/install/install.ps1", text), text)
        text = 'git("show", TAG + ":build/install/install.ps1")\n'
        self.assertEqual(rules.rewrite("tests/example.py", text), text)

    def test_dot_relative_powershell_commands_and_their_guards_follow_the_tool(self):
        rules = Rules(self.files)
        source = (r"./build/make_gui.ps1 -Edition advanced" + "\n"
                  + r".\build\make_gui.ps1" + "\n"
                  + r're.findall(r"\./build/make_gui\.ps1(?! -Edition)", steps)' + "\n"
                  + r"./build/dist/payload.zip" + "\n")
        expected = (r"./scripts/build/make_gui.ps1 -Edition advanced" + "\n"
                    + r".\scripts\build\make_gui.ps1" + "\n"
                    + r're.findall(r"\./scripts/build/make_gui\.ps1(?! -Edition)", steps)' + "\n"
                    + r"./build/dist/payload.zip" + "\n")
        self.assertEqual(rules.rewrite("tests/example.py", source), expected)

    def test_import_directory_alias_moves_without_changing_the_output_directory(self):
        text = ('_BUILD = str(ROOT / "build")\r\n'
                'sys.path.insert(0, _BUILD)\r\n'
                'out = str(ROOT / "build")\r\n'
                'sys.path.append(str(ROOT / "build" / "l10n"))\r\n')
        expected = text.replace('_BUILD = str(ROOT / "build")',
                                '_BUILD = str(ROOT / "scripts" / "build")')
        expected = expected.replace('ROOT / "build" / "l10n"', 'ROOT / "scripts" / "build" / "l10n"')
        self.assertEqual(Rules(self.files).rewrite("tests/example.py", text), expected)
        loop = ('for folder in (ROOT / "src", ROOT / "build"):\n'
                '    sys.path.insert(0, str(folder))\n')
        self.assertEqual(Rules(self.files).rewrite("tests/example.py", loop),
                         loop.replace('ROOT / "build"', 'ROOT / "scripts" / "build"'))

    def test_computed_read_of_a_packaging_tool_moves(self):
        text = 'source = (ROOT / "build" / script).read_text(encoding="utf-8")\n'
        expected = text.replace('ROOT / "build"', 'ROOT / "scripts" / "build"')
        self.assertEqual(Rules(self.files).rewrite("tests/test_rust_lanes.py", text), expected)

    def test_build_tool_root_depth_changes_and_output_ignore_is_anchored(self):
        rules = Rules(self.files)
        old = 'ROOT = Path(__file__).resolve().parents[1]\nBUILT = ROOT / "build"\n'
        self.assertEqual(rules.rewrite("build/community_check.py", old), old.replace('parents[1]', 'parents[2]'))
        ignores = 'build/cache/\r\nbuild/stage/\r\nbuild/dist/\r\nbuild/*.exe\r\n*.stackdump\r\n'
        self.assertEqual(output_ignore(ignores), '/build/\r\n*.stackdump\r\n')

    def test_community_workflow_selects_the_tool_in_its_main_checkout(self):
        rules = Rules(self.files)
        text = "      - name: Check\r\n        run: python build/community_check.py --check\r\n"
        changed = rules.rewrite(".github/workflows/community-report.yml", text)
        self.assertIn('tool="scripts/build/community_check.py"\r\n', changed)
        self.assertIn('then tool="build/community_check.py"; fi\r\n', changed)
        self.assertTrue(changed.endswith('python "$tool" --check\r\n'))
        with self.assertRaisesRegex(ValueError, "expected 1 community tool"):
            rules.rewrite(".github/workflows/community-report.yml", text + text)

    def test_rust_source_can_follow_a_multiline_installer_path(self):
        rules = Rules(self.files)
        text = 'root\n    .join("build")\n    .join("rust_install")\n    .join("install.ps1")\n'
        expected = 'root\n    .join("src")\n    .join("setup")\n    .join("rust")\n    .join("install.ps1")\n'
        self.assertEqual(rules.rewrite("src/rust/tests/example.rs", text), expected)

    def test_manifest_relative_include_and_python_helper_parts_follow_the_installer(self):
        rules = Rules(self.files)
        rust = 'include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../../build/rust_install/install.ps1"))'
        self.assertEqual(rules.rewrite("src/rust/crates/car-bin/tests/fixture.rs", rust),
                         rust.replace('build/rust_install', 'src/setup/rust'))
        python = '_text("build", "rust_install", "install.ps1")'
        self.assertEqual(rules.rewrite("tests/fixture.py", python),
                         '_text("src", "setup", "rust", "install.ps1")')

    def test_counted_climbs_keep_the_repo_and_the_nearer_tool_folder(self):
        old = 'ROOT = Path(__file__).resolve().parents[2]\nHERE = Path(__file__).resolve().parent.parent\n'
        self.assertEqual(python_climbs("build/nested/tool.py", "scripts/build/nested/tool.py", old),
                         old.replace("parents[2]", "parents[3]"))


class SelectionRootTests(unittest.TestCase):
    def test_bare_workspace_names_are_found_in_shell_parts(self):
        for sample in ('workspace=rust', 'if [ "$workspace" = rust ]; then',
                       'tool="$root/build/tool.py"', 'case "$workspace" in rust)',
                       "Join-Path $Root 'gui'", 'workspace: [rust, advanced/rust]'):
            with self.subTest(sample=sample):
                self.assertIsNotNone(SHELL_ROOT.search(sample))

    def test_temp_directory_and_unchanged_repo_roots_are_distinguished(self):
        module = Module(None, "tests/sample.py", """
from tempfile import TemporaryDirectory
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]
with TemporaryDirectory() as folder:
    Path(folder).glob("*.txt")
(ROOT / "docs").glob("*.md")
""")
        roots = [next(iter(site[2])) for site in module.selectors().values()]
        self.assertEqual([(root.kind, root.path) for root in roots],
                         [("temporary", "."), ("repository", "docs")])

    def test_an_inherited_fixture_uses_the_constructor_argument(self):
        module = Module(None, "tests/sample.py", """
import tempfile
from pathlib import Path
class Scratch:
    def __init__(self, root):
        self.directory = root / "home"
class Case:
    def setup(self):
        self.scratch = Scratch(Path(tempfile.mkdtemp()))
class Inherited(Case):
    def probe(self):
        self.scratch.directory.glob("*.txt")
""")
        site, = module.selectors().values()
        root, = site[2]
        self.assertEqual((root.kind, root.path), ("temporary", "home"))

    def test_fixture_methods_and_literal_folder_choices_are_resolved(self):
        module = Module(None, "tests/sample.py", """
import tempfile
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]
class Case:
    def setup(self):
        self.root = Path(tempfile.mkdtemp())
    def home(self):
        return self.root / "home"
    @property
    def state(self):
        return self.home() / "config"
    def probe(self):
        self.state.glob("*.sqlite")
for edition in ("standard", "advanced"):
    (ROOT / "fixtures" / edition).glob("*.json")
""")
        local, checkout = module.selectors().values()
        self.assertEqual({(root.kind, root.path) for root in local[2]}, {("temporary", "home/config")})
        self.assertEqual({root.path for root in checkout[2]}, {"fixtures/standard", "fixtures/advanced"})

    def test_comprehensions_use_their_own_root_bindings(self):
        module = Module(None, "tests/sample.py", """
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]
folder, bare = (ROOT / "outside", ROOT)
files = [path for folder in (bare / "one", bare / "two") for path in folder.rglob("*.py")]
""")
        site, = module.selectors().values()
        self.assertEqual({root.path for root in site[2]}, {"one", "two"})

    def test_readable_narrowing_and_deleted_selectors_stay_open(self):
        with tempfile.TemporaryDirectory() as folder:
            before, after = (Path(folder) / name for name in ("before", "after"))
            common = {"tests/probe.py", "doc/a.md", "doc/b.md"}
            for root in (before, after):
                source = root / "tests/probe.py"
                source.parent.mkdir(parents=True)
                body = '(ROOT / "doc").glob("*.md")\n(ROOT / "doc").rglob("*.md")\n'
                if root == after:
                    body = '(ROOT / "doc").glob("a.md")\n'
                source.write_text('from pathlib import Path\nROOT = Path(__file__).resolve().parents[1]\n' + body,
                                  encoding="utf-8")
            with mock.patch.object(move_sources, "names", return_value=sorted(common)):
                settled, removed, deltas = resolve_inventory(before, after, {"tests/probe.py": [(3, "glob")]})
            self.assertEqual(settled, {})
            self.assertEqual(removed, {"tests/probe.py": [(4, "rglob")]})
            self.assertEqual(deltas["tests/probe.py"][0]["removed"], ["doc/b.md"])


class MoveTests(unittest.TestCase):
    def test_package_dlls_and_fast_check_share_the_moved_workspace(self):
        workflow = ('working-directory: rust\n'
                    'if [ "${{ matrix.workspace }}" = rust ]; then\n'
                    'CAR_CORE_DLL="$GITHUB_WORKSPACE/rust/target/release/car_core.dll"\n'
                    'CAR_CORE_DLL="$GITHUB_WORKSPACE/advanced/rust/target/release/car_core.dll"\n'
                    'part: [standard, advanced-days, advanced-rest]\n')
        expected = (workflow.replace('working-directory: rust', 'working-directory: src/rust')
                    .replace('= rust ]', '= src/rust ]')
                    .replace('$GITHUB_WORKSPACE/', '$GITHUB_WORKSPACE/src/'))
        self.assertEqual(rewrite_text(workflow, ".github/workflows/rust.yml", "keep", self.inventory), expected)
        with self.assertRaisesRegex(ValueError, "relocated workspace consumer"):
            rewrite_text(workflow.replace("= rust ]", "= changed ]"), ".github/workflows/rust.yml", "keep", self.inventory)

    def test_repeat_workspace_tuple_and_moved_reader_parent(self):
        text = 'STANDARD, ADVANCED = ("rust", "car-harness"), ("advanced/rust", "car-adv")\n'
        inventory = {"rust", "advanced", "advanced/rust"}
        self.assertEqual(path_rewrite(text, "tests/repeatcheck/repeatrust.py", "keep", inventory),
                         'STANDARD, ADVANCED = ("src/rust", "car-harness"), ("src/advanced/rust", "car-adv")\n')
        reader = 'ROOT = Path(__file__).resolve().parents[4]\n'
        self.assertEqual(self.rewrite(reader, "rust/crates/car-ui/tests/readers.py"), reader.replace('[4]', '[5]'))

    def test_intended_text_keeps_escapes_number_spelling_and_line_endings(self):
        path = "tests/rustdiff/intended.json"
        old = '{\r\n  "at" : "rust/crates/core/src/lib.rs", "seconds": 1.00e+0, "text": "\\u1234"\r\n}\r\n'
        inventory = {"rust", "rust/crates", "rust/crates/core/src/lib.rs"}
        self.assertEqual(rewrite_text(old, path, "keep", inventory), old.replace('"rust/', '"src/rust/'))

    def test_preflight_reuses_the_original_judge_for_unchanged_files(self):
        root = Path(__file__).resolve().parents[2]
        source = (root / "tests" / "test_tag_amendments.py").read_text(encoding="utf-8")
        listing = {key: {} for key in ("amended", "retired", "restored", "dev", "no_verdict")}
        tagged = {"example.py": b"old"}
        self.assertEqual(judge_baseline(source, listing, tagged, tagged, digest), [])
        self.assertTrue(judge_baseline(source, listing, tagged, {"example.py": b"other"}, digest))

    def test_migration_preview_checks_the_plan_without_audit_or_writes(self):
        root = Path(".")
        with (mock.patch.object(move_sources, "move_plan", return_value=(["rust/fixture.txt"], [])),
              mock.patch.object(move_sources, "git", return_value=b"base\n"),
              mock.patch.object(move_sources, "blobs", return_value={"rust/fixture.txt": b"source"}),
              mock.patch.object(move_sources, "move") as move,
              mock.patch.object(move_sources, "rewrite_plan") as plan,
              mock.patch.object(move_sources, "measure_reads") as measure,
              mock.patch.object(move_sources, "apply_rewrite") as apply):
            move_sources.migrate(root, "keep", True)
        move.assert_called_once_with(root, "keep", True)
        plan.assert_called_once_with(root, "keep", "base", None, ["rust/fixture.txt"],
                                     {"src/rust/fixture.txt": b"source"}, moved=False)
        measure.assert_not_called()
        apply.assert_not_called()

    def test_rewrite_requires_renames_with_the_original_blobs(self):
        original = b"100644 blob original\trust/fixture.txt\0"
        staged = b"100644 original 0\tsrc/rust/fixture.txt\0"
        with mock.patch.object(move_sources, "git", side_effect=(original, staged)):
            move_sources.verify_moved_index(Path("."), "base", "keep")
        with mock.patch.object(move_sources, "git", side_effect=(original, staged.replace(b"original", b"edited"))):
            with self.assertRaisesRegex(ValueError, "src/rust/fixture.txt"):
                move_sources.verify_moved_index(Path("."), "base", "keep")

    def test_the_offline_build_can_find_the_installed_toolchain_from_scratch_home(self):
        with mock.patch.dict(move_sources.os.environ, {"RUSTUP_HOME": "toolchains", "CARGO_HOME": "crate-cache"}):
            env = move_sources.rust_environment({"USERPROFILE": "scratch-profile", "CODEX_HOME": "scratch-codex"})
        self.assertEqual(env["USERPROFILE"], "scratch-profile")
        self.assertEqual(env["CODEX_HOME"], "scratch-codex")
        self.assertEqual((env["RUSTUP_HOME"], env["CARGO_HOME"]), ("toolchains", "crate-cache"))
        self.assertEqual((env["RUSTUP_AUTO_INSTALL"], env["CARGO_NET_OFFLINE"]), ("0", "true"))

    def test_only_repository_enumeration_targets_are_recorded(self):
        inventory = path_inventory(["src/core.py", "build/tool.py"])
        self.assertTrue(repository_enumeration("src", inventory))
        self.assertTrue(repository_enumeration("src/*.py", inventory))
        self.assertFalse(repository_enumeration("build/cache/scratch/home/config", inventory))

    def test_read_audit_detects_an_added_or_removed_open(self):
        # Each audit hook lives in its own interpreter, as it does during the
        # migration. The fixture's tracked input names stand in for ls-files.
        scripts = Path(__file__).resolve().parent
        cache = scripts.parents[1] / "build" / "cache"
        cache.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=cache) as folder:
            root = Path(folder)
            (root / "tests").mkdir()
            files = ["input-a.txt", "input-b.txt", "input-c.txt"]
            for name in files:
                (root / name).write_text(name, encoding="utf-8")
            program = ("import sys; from pathlib import Path; sys.path.insert(0, sys.argv[1]); "
                       "import source_layout_move as m; m.names = lambda root: sys.argv[3:]; "
                       "m.READ_CASES['fixture.py'] = 'test_fixture'; m.audit_case(Path(sys.argv[2]), 'fixture.py')")

            def traced(wanted):
                source = ('import unittest\nfrom pathlib import Path\nclass Fixture(unittest.TestCase):\n'
                          '    def test_read(self):\n        root = Path(__file__).resolve().parents[1]\n'
                          '        for name in ' + repr(wanted) + ':\n            (root / name).read_bytes()\n')
                (root / "tests" / "test_fixture.py").write_text(source, encoding="utf-8")
                run = subprocess.run([sys.executable, "-B", "-c", program, str(scripts), str(root), *files],
                                     capture_output=True, encoding="utf-8",
                                     creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
                self.assertEqual(run.returncode, 0, run.stderr)
                return json.loads(run.stdout)["files"]

            before = traced(files[:2])
            self.assertEqual(before, files[:2])
            entry = {"files": before, "sha256": read_digest(before)}
            self.assertTrue(read_set_matches(entry, traced(files[:2])))
            self.assertFalse(read_set_matches(entry, traced(files[:1])))
            self.assertFalse(read_set_matches(entry, traced(files)))

    def test_same_reads_plants(self):
        files = ["gui/Window.cs", "gui/Other.cs"]
        entry = {"files": sorted(files), "sha256": read_digest(files)}
        self.assertTrue(read_set_matches(entry, files))
        self.assertFalse(read_set_matches(entry, files[:1]))
        self.assertFalse(read_set_matches(entry, files + ["gui/Extra.cs"]))
        path = "tests/test_release_list_bound.py"
        old = b'files = [*sorted((ROOT / "src").rglob("*.py"))]\nself.assertEqual(count, 1)\n'
        inventory = {path, "src", "src/auto_resume.py", "src/codex_auto_resume"}
        moved = rewrite_text(old.decode(), path, "keep", inventory).encode()
        self.assertTrue(same_reads_ast(old, moved, path, "keep", inventory))
        self.assertFalse(same_reads_ast(old, moved.replace(b"assertEqual", b"assertNotEqual"), path, "keep", inventory))
        self.assertFalse(same_reads_ast(old, moved.replace(b"count, 1", b"count, 2"), path, "keep", inventory))

    def test_standards_and_released_helper_are_exact(self):
        inventory = {"gui", "gui/Window.cs", "docs/STANDARDS.md"}
        old = b'Only gui/Window.cs reads this.\n'
        moved = b'Only src/gui/Window.cs reads this.\n'
        self.assertTrue(path_only(old, moved, "docs/STANDARDS.md", "keep", inventory))
        self.assertFalse(path_only(old, moved.replace(b"Only", b"Also"), "docs/STANDARDS.md", "keep", inventory))
        source = ('AMENDED_MODULES = {\n}\n'
                  'self.assertTrue(unchanged(name), "tests/%s.py is not the file %s has" % (name, TAG))\n'
                  'self.assertIn(name, neutral.MODULES)\n')
        amended = released_gate_source(source, b"scan")
        self.assertIn(digest(b"scan"), amended)
        self.assertIn('"2026-12-22", "the folder move: reads the same files (maintainer)"', amended)

    inventory = path_inventory(["gui/Window.cs", "advanced/gui/Window.cs", COMPAT,
                                "rust/GROUNDWORK.md", "rust/crates/core/Cargo.toml",
                                "advanced/rust/crates/adv/Cargo.toml", "fixture/test_a.py"])

    def rewrite(self, text, path="fixture/test_a.py", compat="move"):
        return path_rewrite(text, path, compat, self.inventory)

    def test_fixed_tag_archive_and_installer_comment_are_preserved(self):
        old = '"advanced/src/codex_auto_resume_advanced"], capture_output=True'
        inventory = self.inventory | {"advanced/src", "advanced/src/codex_auto_resume_advanced"}
        self.assertEqual(path_rewrite(old, "tests/test_rust_install.py", "keep", inventory), old)
        comment = '# (gui/Window.cs) old release contract\n'
        self.assertEqual(path_rewrite(comment, "build/rust_install/install.ps1", "keep", inventory), comment)
        self.assertEqual(path_rewrite(comment, "build/install/install.ps1", "keep", inventory),
                         comment.replace('gui/', 'src/gui/'))

    def test_revision_paths_depend_on_the_tree_and_preserve_missing_archive_error(self):
        name = "advanced/src/codex_auto_resume_advanced"
        with mock.patch("source_layout_move.subprocess.run") as run:
            run.side_effect = lambda argv, **kw: mock.Mock(returncode=0 if argv[-1] in ("old:" + name, "new:src/" + name) else 1)
            self.assertEqual(revision_path(Path('.'), "old", name), name)
            self.assertEqual(revision_path(Path('.'), "new", name), "src/" + name)
            self.assertEqual(revision_path(Path('.'), "missing", name, missing_ok=True), name)
            with self.assertRaises(ValueError):
                revision_path(Path('.'), "missing", name)

    def test_inline_parent_path_and_artifact_download_root(self):
        old = 'Path(__file__).resolve().parents[2] / "advanced" / "gui" / "Window.cs"'
        self.assertEqual(self.rewrite(old, "advanced/fixture/test_example.py"),
                         'Path(__file__).resolve().parents[3] / "src" / "advanced" / "gui" / "Window.cs"')
        old = 'name: rust-release-build\n          path: .\n'
        self.assertEqual(self.rewrite(old, ".github/workflows/rust.yml"), old.replace('path: .', 'path: src'))
        self.assertEqual(self.rewrite(old.replace('rust-release-build', 'rustdiff-build'), ".github/workflows/rustdiff.yml"),
                         old.replace('rust-release-build', 'rustdiff-build').replace('path: .', 'path: src'))
        self.assertEqual(self.rewrite("if: matrix.workspace == 'rust'", ".github/workflows/rust.yml"),
                         "if: matrix.workspace == 'src/rust'")
        self.assertIn("hashFiles('src/rust/Cargo.toml') != '' && 'src' || '.'",
                      self.rewrite(old, ".github/workflows/sync-ko.yml"))

    def test_vocab_archive_selects_only_core_and_revision_advanced_tree(self):
        source = ('    if kind == "advanced":\n        sys.path.insert(0, str(source / "advanced" / "src"))\n'
                  '        result["advanced"] = collect(source / "advanced" / "src", ADVANCED, EXCLUDED)\n'
                  '        trees = ("src", "advanced/src") if advanced else ("src",)\n')
        moved = rewrite_text(source, "build/vocab_export.py", "keep", self.inventory | {"advanced/src"})
        self.assertIn('trees = ("src/codex_auto_resume",)', moved)
        self.assertIn('revision_path(repo, commit, "advanced/src", missing_ok=True)', moved)
        self.assertIn('collect(advanced_source, ADVANCED,', moved)

    def test_manifest_path_key_moves_without_reblessing_digest(self):
        old = '{"gui/Window.cs": "' + 'a' * 64 + '"}'
        self.assertEqual(self.rewrite(old, "assets/screenshots.json"), old.replace('gui/', 'src/gui/'))

    def test_formatting_runs_each_workspace_package_separately(self):
        metadata = {"workspace_members": ["ui", "core"], "packages": [
            {"id": name, "name": "car-" + name} for name in ("ui", "core", "outside")]}

        def result(command, **_):
            output = json.dumps(metadata) if command[1] == 'metadata' else ''
            return subprocess.CompletedProcess(command, 0, output)

        with mock.patch("source_layout_move.subprocess.run", side_effect=result) as run:
            format_workspaces(Path('.'))
        self.assertEqual([call.kwargs['cwd'].as_posix() for call in run.call_args_list],
                         ['src/rust'] * 3 + ['src/advanced/rust'] * 3)
        commands = [call.args[0] for call in run.call_args_list]
        self.assertEqual(commands, [
            ['cargo', 'metadata', '--no-deps', '--locked', '--offline', '--format-version', '1'],
            ['cargo', 'fmt', '--package', 'car-core'],
            ['cargo', 'fmt', '--package', 'car-ui'],
        ] * 2)

    def test_a_failing_child_reports_both_output_streams(self):
        output = io.StringIO()
        program = "import sys; print('progress', flush=True); print('diagnostic', file=sys.stderr); sys.exit(9)"
        with redirect_stdout(output), self.assertRaises(subprocess.CalledProcessError) as failed:
            move_sources.check_command([sys.executable, '-c', program], Path.cwd(), None)
        self.assertEqual(failed.exception.returncode, 9)
        self.assertEqual(output.getvalue().splitlines(), ['progress', 'diagnostic'])

    def test_paths(self):
        for path in self.inventory - {"."}:
            self.assertEqual(old_path(new_path(path)), path)
        self.assertEqual(new_path("rust/GROUNDWORK.md"), "docs/rust/GROUNDWORK.md")

    def test_repository_and_installed_paths(self):
        text = 'ROOT / "gui" / "Window.cs"\r\n"advanced/gui/Window.cs"\r\n"build/advanced/Window.cs"\r\n'
        expected = 'ROOT / "src" / "gui" / "Window.cs"\r\n"src/advanced/gui/Window.cs"\r\n"build/advanced/Window.cs"\r\n'
        self.assertEqual(self.rewrite(text), expected)

    def test_relative_cross_workspace(self):
        text = 'path = "../../../../rust/crates/core/Cargo.toml"'
        self.assertEqual(self.rewrite(text, "advanced/rust/crates/adv/Cargo.toml"), text)
        self.assertEqual(self.rewrite('include!("../../../fixture/test_a.py")', "rust/crates/core/build.rs"),
                         'include!("../../../../fixture/test_a.py")')
        self.assertEqual(self.rewrite(r'include!(r"..\..\..\fixture\test_a.py")', "rust/crates/core/build.rs"),
                         r'include!(r"..\..\..\..\fixture\test_a.py")')
        self.assertEqual(self.rewrite('Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixture/test_a.py")',
                                      "rust/crates/core/tests/check.rs"),
                         'Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../fixture/test_a.py")')
        self.assertEqual(self.rewrite('concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixture/test_a.py")',
                                      "rust/crates/core/tests/check.rs"),
                         'concat!(env!("CARGO_MANIFEST_DIR"), "/../../../../fixture/test_a.py")')

    def test_compat_choice(self):
        self.assertEqual(self.rewrite(COMPAT, compat="keep"), COMPAT)
        self.assertEqual(self.rewrite('ROOT / "advanced" / "compat"', compat="keep"), 'ROOT / "advanced" / "compat"')
        self.assertEqual(self.rewrite(COMPAT), "src/" + COMPAT)

    def test_root_wildcards(self):
        self.assertEqual(self.rewrite("rust/** text eol=lf\ngui/*.cs"), "src/rust/** text eol=lf\nsrc/gui/*.cs")

    def test_workflow_assertions_and_paired_source_roots(self):
        text = 'assert "(cd rust && cargo build)" in workflow\nfor folder in ("rust", "advanced/rust"):\n    pass\n'
        expected = 'assert "(cd src/rust && cargo build)" in workflow\nfor folder in ("src/rust", "src/advanced/rust"):\n    pass\n'
        self.assertEqual(self.rewrite(text), expected)
        self.assertEqual(self.rewrite(r'"rust/target/debug/examples/probe.exe\n"'),
                         r'"src/rust/target/debug/examples/probe.exe\n"')
        self.assertEqual(self.rewrite(r'edition: \[standard, advanced\]\s*$'),
                         r'edition: \[standard, advanced\]\s*$')

    def test_branch_links_keep_tag_history(self):
        base = "https://github.com/ExampleUser/codex-auto-resume-windows/blob/"
        self.assertEqual(self.rewrite(base + "main/rust/GROUNDWORK.md"), base + "main/docs/rust/GROUNDWORK.md")
        self.assertEqual(self.rewrite(base + "v0.6.26/rust/GROUNDWORK.md"), base + "v0.6.26/rust/GROUNDWORK.md")

    def test_legacy_tag_reader_searches_both_layouts(self):
        old = ('launcher = show("gui/McpLauncher.cs")\n'
               'for path in matching(ref, pattern, "gui/*.cs"):\n    pass\n')
        expected = ('launcher = show("gui/McpLauncher.cs") or show("src/gui/McpLauncher.cs")\n'
                    'for path in matching(ref, pattern, "gui/*.cs", "src/gui/*.cs"):\n    pass\n')
        self.assertEqual(rewrite_text(old, "rust/tools/legacy_lines.py", "keep", self.inventory), expected)

    def test_repository_parent_index(self):
        text = 'ROOT = Path(__file__).resolve().parents[2]\nADVANCED = Path(__file__).resolve().parents[1]\n'
        expected = 'ROOT = Path(__file__).resolve().parents[3]\nADVANCED = Path(__file__).resolve().parents[1]\n'
        self.assertEqual(self.rewrite(text, "advanced/fixture/test_a.py"), expected)
        installed = 'home = Path(__file__).resolve().parents[3] if root is None else Path(root)'
        self.assertEqual(self.rewrite(installed, "advanced/src/codex_auto_resume_advanced/registry.py"), installed)
        rust = 'Path::new(env!("CARGO_MANIFEST_DIR"))\n    .ancestors()\n    .nth(3)'
        self.assertEqual(self.rewrite(rust, "rust/crates/core/tests/check.rs"), rust.replace("nth(3)", "nth(4)"))
        alias = 'HERE = Path(__file__).resolve().parent\nCORE = HERE.parents[1] / "src"\n'
        self.assertEqual(self.rewrite(alias, "advanced/fixture/test_a.py"), alias.replace("parents[1]", "parents[2]"))

    def test_path_proof_rejects_any_other_edit(self):
        before = b'ROOT / "gui"\nassert count == 1\n# src/gui already exists\n'
        after = self.rewrite(before.decode()).encode()
        self.assertTrue(path_only(before, after, "fixture/test_a.py", "move", self.inventory))
        self.assertTrue(path_only(before, after.replace(b"\n", b"\r\n"), "fixture/test_a.py", "move", self.inventory))
        self.assertFalse(path_only(before, after.replace(b"== 1", b"== 0"), "fixture/test_a.py", "move", self.inventory))
        self.assertFalse(path_only(before, after + b"# other change\n", "fixture/test_a.py", "move", self.inventory))

    def test_authenticated_amendment(self):
        approved = b"assert count == 2\n"
        ledger = {"amended": {"test.py": {"sha256": digest(approved)}}}
        self.assertEqual(authenticated("test.py", b"tag", ledger, approved), (approved, "amended"))
        self.assertIsNone(authenticated("test.py", b"tag", ledger, b"other")[0])


if __name__ == "__main__":
    unittest.main()
