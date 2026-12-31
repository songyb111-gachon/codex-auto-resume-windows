"""Contracts between the checkout's callers, scripts and native programs and the published package."""
from __future__ import annotations

import ast
import importlib
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import srcscan
import source_tree

ROOT = srcscan.ROOT


class OneSenderTests(unittest.TestCase):
    def test_nothing_injects_items_into_a_conversation(self):
        """v0.6.15-beta: Codex's thread/inject_items writes items into a conversation - a subagent's among them - and
        neither edition ever calls it: a parent hears of its subagents in its own continuation (the advanced
        engine/subagent.py), and nothing is ever written to a subagent. No source file of either names it."""
        root = Path(__file__).resolve().parents[1]
        named = sorted(str(path.relative_to(root)) for folder in ("src", "src/advanced/src")
                       for path in source_tree.sources(root, folder) if path.suffix in (".py", ".ps1", ".js", ".cs")
                       and "inject_items" in path.read_text(encoding="utf-8", errors="replace"))
        self.assertEqual(named, [])


class EntryPointTests(unittest.TestCase):
    """Names another program calls. Moving one is a change to that program too."""

    ENTRY_POINTS = (
        # (module, name, a file that calls it by that name, the text it calls it with)
        ("codex_auto_resume.cli", "main", "src/auto_resume.py", "from codex_auto_resume.cli import main"),
        ("codex_auto_resume.cli", "main", "scripts/plugin_setup.py", "from codex_auto_resume.cli import main"),
        # v0.6.27 (P6 S6.2a): the window and the MCP launcher no longer start Python - they run the installation's core,
        # `codex-auto-resume.exe bridge ...` and `mcp` (tests/test_window_core.py) - so controlcli's and mcpserver's rows,
        # which named src/gui/SettingsApp.cs, src/gui/Dashboard.cs and gui/McpLauncher.cs as their callers, went with them.
        ("codex_auto_resume.app", "App", "scripts/plugin_setup.py", "from codex_auto_resume.app import App"),
        ("codex_auto_resume.config", "Paths", "scripts/plugin_setup.py", "config.Paths("),
        ("codex_auto_resume.control", "Control", "scripts/plugin_setup.py", "control.Control("),
    )

    def test_every_entry_point_is_where_its_callers_look(self):
        for module, name, caller, spelled in self.ENTRY_POINTS:
            with self.subTest(module=module, name=name, caller=caller):
                self.assertIn(spelled, (ROOT / caller).read_text(encoding="utf-8"),
                              "the caller no longer names it this way; update this table with it")
                self.assertTrue(callable(getattr(importlib.import_module(module), name, None)))

    def test_the_messages_shim_answers_the_older_setup_scripts(self):
        """Every release up to v0.6.4 ships a scripts/plugin_setup.py that imports
        `codex_auto_resume.messages` and calls `messages.text(key)`, and the uninstaller's
        tests run v0.5.3's against this package. The sentences live in l10n now; `messages`
        is a one-line shim, and nothing in the package imports it."""
        from codex_auto_resume import l10n, messages
        self.assertIs(messages.text, l10n.message)
        importers = {srcscan.relative(path) for path in srcscan.package_files()
                     if any(entry.target == "codex_auto_resume.messages" for entry in srcscan.imports(path))}
        self.assertEqual(importers, set())

    def test_the_bridge_still_answers_to_serve(self):
        """The window starts the bridge as `... controlcli main serve` and talks to it for as
        long as it is open."""
        from codex_auto_resume import controlcli
        self.assertEqual(controlcli.build_parser().parse_args(["serve"]).command, "serve")


class PinnedPathTests(unittest.TestCase):
    """Paths that are contracts with something outside the package."""

    def test_the_paths_the_launcher_requires_are_files(self):
        """`scripts/watcher_launcher.py` accepts a directory as an installation only if these
        two exist. Its copy is installed into the user's home and is not replaced when the
        application is: an OLDER installed launcher reads these paths from a NEWER
        installation. Turning either into a package, or moving it, makes that launcher refuse
        to start the watcher at the next sign-in - for every existing installation."""
        tree = ast.parse((ROOT / "scripts" / "watcher_launcher.py").read_text(encoding="utf-8"))
        usable = next(node for node in ast.walk(tree) if isinstance(node, ast.FunctionDef) and node.name == "_usable")
        required = []
        for node in ast.walk(usable):
            if isinstance(node, ast.Call) and getattr(node.func, "attr", None) == "is_file":
                parts, value = [], node.func.value
                while isinstance(value, ast.BinOp) and isinstance(value.op, ast.Div):
                    parts.insert(0, value.right.value)
                    value = value.left
                required.append("/".join(parts))
        self.assertEqual(sorted(required), ["src/auto_resume.py", "src/codex_auto_resume/cli.py"])
        tracked = set(srcscan.tracked())
        for relative in required:
            with self.subTest(relative):
                self.assertTrue(srcscan.source(relative).is_file(), relative)
                self.assertIn(relative, tracked)

    def test_the_entry_script_and_the_cli_stay_files(self):
        """In users' HKCU Run values (the entry script) and in installed launchers (both)."""
        self.assertTrue((ROOT / "src" / "auto_resume.py").is_file())
        self.assertFalse((ROOT / "src" / "auto_resume").exists())
        self.assertEqual(srcscan.files_of("codex_auto_resume.cli"),
                         [srcscan.modules()["codex_auto_resume.cli"]])
        self.assertEqual(srcscan.relative(srcscan.modules()["codex_auto_resume.cli"]), "codex_auto_resume/cli.py")

    def test_files_other_programs_name_are_where_they_look(self):
        """The release and the bootstrap check the archive for mcpserver.py; the bootstrap asks
        whether an installation exists by controlcli.py. (The settings window keyed its strings
        cache on five of the package's files by name until v0.6.27; it keys it on the core that
        answers `strings` since then, tests/test_window_core.py.)"""
        names = {
            ".github/workflows/release.yml": ["payload/app/src/codex_auto_resume/mcpserver.py"],
            "scripts/bootstrap.ps1": ["payload/app/src/codex_auto_resume/mcpserver.py",
                                      "codex_auto_resume\\controlcli.py"],
        }
        for consumer, spelled in names.items():
            text = (ROOT / consumer).read_text(encoding="utf-8")
            for name in spelled:
                with self.subTest(consumer=consumer, name=name):
                    self.assertIn(name, text)
                    self.assertTrue(srcscan.source("src/" + name.replace("payload/app/src/", "").replace("\\", "/")).is_file())
        window = ROOT / "src/rust/crates/car-window/src"
        data = (window / "data.rs").read_text(encoding="utf-8")
        self.assertIn('Self::Strings => "strings"', data)
        self.assertIn("data.ask(Read::Strings)", data)
        for path in window.rglob("*.rs"):
            source = path.read_text(encoding="utf-8")
            # The version pill test creates a dummy Python package.
            if path.name == "pill_tests.rs":
                source = source.replace('package.join("__init__.py")', "")
            self.assertNotRegex(source, r'"[^"\n]*\.py"', path)
            self.assertNotIn("strings-cache.json", source, path)


if __name__ == "__main__":
    unittest.main()
