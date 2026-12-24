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

import move_sources
from move_sources import (COMPAT, authenticated, digest, new_path, old_path,
                          path_inventory, path_only, path_rewrite, rewrite_text, revision_path, format_workspaces,
                          read_digest, read_set_matches, same_reads_ast, released_gate_source, repository_enumeration)
from migration_gate import judge_baseline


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
        root = Path(__file__).resolve().parents[1]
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
        cache = scripts.parent / "build" / "cache"
        cache.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=cache) as folder:
            root = Path(folder)
            (root / "tests").mkdir()
            files = ["input-a.txt", "input-b.txt", "input-c.txt"]
            for name in files:
                (root / name).write_text(name, encoding="utf-8")
            program = ("import sys; from pathlib import Path; sys.path.insert(0, sys.argv[1]); "
                       "import move_sources as m; m.names = lambda root: sys.argv[3:]; "
                       "m.READ_CASES['fixture.py'] = 'test_fixture'; m.audit_case(Path(sys.argv[2]), 'fixture.py')")

            def traced(wanted):
                source = ('import unittest\nfrom pathlib import Path\nclass Fixture(unittest.TestCase):\n'
                          '    def test_read(self):\n        root = Path(__file__).resolve().parents[1]\n'
                          '        for name in ' + repr(wanted) + ':\n            (root / name).read_bytes()\n')
                (root / "tests" / "test_fixture.py").write_text(source, encoding="utf-8")
                run = subprocess.run([sys.executable, "-B", "-c", program, str(scripts), str(root), *files],
                                     capture_output=True, check=True, encoding="utf-8",
                                     creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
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
        with mock.patch("move_sources.subprocess.run") as run:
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

        with mock.patch("move_sources.subprocess.run", side_effect=result) as run:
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
