"""Contracts shared by the panel and both native Dashboard builds."""
from pathlib import Path
import re
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
CRATES = ROOT / "src/rust/crates"
ADVANCED = ROOT / "src/advanced/rust/crates/car-adv-window"
sys.path.insert(0, str(ROOT / "tests"))
import rustscan  # noqa: E402


class NativeWindowTests(unittest.TestCase):
    def test_workers_do_not_intercept_compiler_calls_for_the_old_window(self):
        runner = (ROOT / "scripts/test_parts.py").read_text(encoding="utf-8")
        self.assertNotIn("CAR_GUI_CACHE", runner)
        self.assertNotIn("guibuild.py", runner)
        self.assertFalse((ROOT / "tests/guibuild.py").exists())

    def test_every_tracked_window_module_is_reachable_from_a_crate_root(self):
        for crate in [CRATES / name for name in ("car-window", "car-ui", "car-tray", "car-installer")] + [ADVANCED]:
            with self.subTest(crate=crate.name):
                folder = crate / "src"
                names = subprocess.check_output(
                    ["git", "-C", str(ROOT), "ls-files", "-z", "--cached", "--others",
                     "--exclude-standard", "--", folder.relative_to(ROOT).as_posix()],
                ).decode("utf-8").split("\0")
                expected = {ROOT / name for name in names if name.endswith(".rs")}
                self.assertTrue(expected)
                if crate == ADVANCED:
                    # Both editions compile the same gap scanner in their tests.
                    expected.add(CRATES / "car-window/src/display/scan_gaps.rs")
                self.assertEqual(rustscan.modules(folder), expected)

    def test_the_panel_and_all_native_list_paths_allow_ten_rows(self):
        for assets in (ROOT / "src/codex_auto_resume/mcp/assets", CRATES / "car-control/assets"):
            script = (assets / "panel.js").read_text(encoding="utf-8")
            self.assertIn("var COMBO_ROWS = 10;", script)
            self.assertIn("Math.min(items.length, COMBO_ROWS)", script)
            css = (assets / "panel.css").read_text(encoding="utf-8")
            self.assertIn("max-height: calc(2 * var(--space-xs) + 10 * var(--combo-pill) + 9 * var(--space-xs));", css)
        standard = CRATES / "car-window/src"
        for module in (standard / "app/floating.rs", standard / "settings/dropdown.rs",
                       standard / "history/fields.rs", standard / "statistics/period.rs",
                       ADVANCED / "src/dropdown.rs"):
            with self.subTest(module=module):
                source = module.read_text(encoding="utf-8")
                self.assertRegex(source, r"DropList::place\([^;]*?room\.flow,\s*(?:count|3|c\.items\(\)\.len\(\)),\s*10,")

    def test_each_launch_and_each_test_only_exception_is_accounted_for(self):
        # Keep individual invocations, including the second bridge start and
        # both cleanup launches. A new launch in a known file is a change too.
        calls = {}
        interpreters = {}
        shells = {}
        isolated = {}
        entry = (ADVANCED / "src/lib.rs").read_text(encoding="utf-8")
        for suite in ("ledger_tests", "work_tests"):
            self.assertRegex(entry, rf"#\[cfg\(test\)\]\s*mod {suite};")
        for root in [CRATES / name for name in ("car-window", "car-ui", "car-tray", "car-installer")] + [ADVANCED]:
            for path in rustscan.modules(root / "src"):
                name = path.relative_to(CRATES if path.is_relative_to(CRATES) else ADVANCED.parent).as_posix()
                text = path.read_text(encoding="utf-8")
                code = re.sub(r"\s+", "", text)
                # One test counts calls in the carrier's source as a string.
                if name == "car-installer/src/carrier/tests.rs":
                    code = code.replace('source.matches("SystemStarter.launch(")', "")
                targets = re.findall(r"SystemStarter\.(\w+)\(", code)
                if targets:
                    calls[name] = targets
                if root == ADVANCED and "alone" in text:
                    tokens = rustscan.tokenize(text)
                    uses = sum(token.kind == "id" and token.text == "alone"
                               and after.kind == "punct" and after.text == "(" and before.text != "fn"
                               for before, token, after in zip(tokens, tokens[1:], tokens[2:]))
                    if uses:
                        isolated[name] = uses
                if "Command::new" in text:
                    shells[name] = text.count("Command::new")
                    self.assertIn("Command::new(std::env::current_exe().unwrap())", code)
                    self.assertIn(".creation_flags(0x0800_0000)", code)
                names = re.findall(r'(?i)"pythonw?\.exe"', text)
                if names:
                    interpreters[name] = names
                    if name == "car-window/src/bridge/process.rs":
                        production, sep, negative = code.partition("#[cfg(test)]modlifetime{")
                        self.assertTrue(sep)
                        self.assertNotIn('"pythonw.exe"', production)
                        self.assertEqual(negative.count('"pythonw.exe"'), 2)
                self.assertNotRegex(text, "CreateProcess|ShellExecute|AllocConsole|WinExec|CREATE_NEW_CONSOLE|DETACHED_PROCESS")
        self.assertEqual(shells, {"car-adv-window/src/ledger_tests/window.rs": 1})
        self.assertEqual(isolated, {
            "car-adv-window/src/ledger_tests/window.rs": 1,
            "car-adv-window/src/work_tests/waits.rs": 1,
        })
        self.assertEqual(interpreters, {
            "car-window/src/bridge/process.rs": ['"pythonw.exe"'] * 2,
            "car-installer/src/render_job/plans.rs": ['"python.exe"'],
        })
        self.assertEqual(calls, {
            "car-installer/src/contracts.rs": ["start_listed_guarded"],
            "car-installer/src/dashboard.rs": ["launch"],
            "car-installer/src/install.rs": ["launch"],
            "car-window/src/app/replacement.rs": ["launch"],
            "car-window/src/bootstrap.rs": ["launch", "launch"],
            "car-window/src/bootstrap/scratch.rs": ["start_listed", "start_listed"],
            "car-window/src/bootstrap/tests.rs": ["start_listed"],
            "car-window/src/bridge/process.rs": ["launch", "launch", "start_listed", "start_listed"],
            "car-window/src/maintenance/worker.rs": ["launch"],
        })

    def test_window_programs_and_their_console_policy(self):
        for module, fragments in {
            "car-installer/src/dashboard": ['"CodexAutoResumeSettings.exe"', "home.join(PROGRAM)",
                                            "SystemStarter.launch(start)", "with_program_quoted().with_cwd(home)"],
            "car-installer/src/install": ["Spawn::install_cmd(folder,args)", "SystemStarter.launch(spawn)?",
                                          'folder.join("payload/app/bin/codex-auto-resume-setup.exe")',
                                          'Spawn::new([program.as_ref(),"-Answers"])'],
            "car-installer/src/install/shortcut": ['root.join("app/bin/codex-auto-resume.exe")',
                                                   '"desktop-shortcut",action'],
            "car-installer/src/start": ["std::iter::once(walked.to_str()?).chain(args)", "letmutchild=launch(spawn)"],
            "car-installer/src/remove": [r'system_directory()?.join(r"WindowsPowerShell\v1.0\powershell.exe")',
                                         "start_copy(copy.plan(),|_|copy.launch(),installer::allow_foreground)",
                                         "self.0.take().ok_or(io::ErrorKind::InvalidData)?.finish()",
                                         "pwsh::Run::File(script,&words)"],
            # The copy of Settings that removes the installation, and what holds that copy until it can go.
            "car-platform/src/spawn/removal": ['"--uninstall-from",home.to_str()', 'system.join("ping.exe")',
                                               "SystemStarter.start_with_handles(&plan,false,&handles)"],
            "car-window/src/app/replacement": ["std::env::current_exe().ok()?", "Spawn::new(args).with_cwd(exe.parent()?)"],
            "car-window/src/bootstrap": ["pwsh::executable()", "pwsh::Run::File(script(root).to_str()?,&flags)"],
            "car-window/src/bridge/process": ['self.core.to_string_lossy().into_owned(),"bridge".into()',
                                              'args.push("serve".into())', '("pythonw.exe","legacy")'],
            "car-window/src/maintenance/worker": ['explorer(std::env::var("SystemRoot").ok().as_deref())',
                                                  'core.to_string_lossy().as_ref(),"setup","--keep-state"'],
            "car-installer/src/render_job/tests": ['#[path="plans.rs"]modplans;'],
            "car-installer/src/render_job": ['#[cfg(test)]modtests;'],
            "car-platform/src/spawn": ["pubconstCREATE_NO_WINDOW:u32=0x0800_0000;", "self.extra_flags|CREATE_NO_WINDOW"],
        }.items():
            text = (CRATES / (module + ".rs")).read_text(encoding="utf-8")
            code = re.sub(r"\s+", "", text)
            for fragment in fragments:
                with self.subTest(module=module, fragment=fragment):
                    self.assertIn(fragment, code, module)
            if module == "car-window/src/bootstrap":
                self.assertIn("#[cfg(test)]modscratch;", code)
                start = code.split("self.start.start(said,", 1)[1].split("move|answer|", 1)[0]
                self.assertIn("SystemStarter.launch(plan)", start)
            if module == "car-platform/src/spawn/removal":
                product = code.split("#[cfg(test)]", 1)[0]
                self.assertEqual(re.findall(r"SystemStarter\.(\w+)\(", product), ["start_with_handles"])
                self.assertEqual((product.count("Spawn::new("), product.count(".with_program_quoted()")), (2, 2))
            if module == "car-platform/src/spawn":
                self.assertEqual(code.count("spawn.flags()"), 3)
