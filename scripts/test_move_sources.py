"""Isolated tests for the migration's path-only proof and path rules."""
import unittest

from move_sources import (COMPAT, authenticated, digest, new_path, old_path,
                          path_inventory, path_only, path_rewrite, rewrite_text)


class MoveTests(unittest.TestCase):
    inventory = path_inventory(["gui/Window.cs", "advanced/gui/Window.cs", COMPAT,
                                "rust/GROUNDWORK.md", "rust/crates/core/Cargo.toml",
                                "advanced/rust/crates/adv/Cargo.toml", "fixture/test_a.py"])

    def rewrite(self, text, path="fixture/test_a.py", compat="move"):
        return path_rewrite(text, path, compat, self.inventory)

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
