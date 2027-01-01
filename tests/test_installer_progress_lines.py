"""The setup window's bar moves only as far as the work really is (the maintainer, 2026-10-21).

It used to jump to a step's place when the step began and then sit there. Now the steps that count what they do say
so on a progress line of their own - `progress: <step> <done>/<total>` - and the bar takes that share of the way to the
next milestone; nothing moves it with time. What it draws glides up to that place and never past it.

* ScriptTests - install.ps1's own pieces, lifted into scratch folders as tests/test_installer.py lifts them (never the
  real installer, never a real home): no progress line without CODEX_AUTO_RESUME_PROGRESS_LINES and real counts with
  it, at most one a percent; the copy and the removal counting what they do; the variable kept from what lives on.
* PythonTests - setup's steps and the health check's checks, counted only when asked.
* RouteTests - every way the window starts an installer asks for the lines, and only that way.
"""
from __future__ import annotations

from scripts.build import ref26
import contextlib
import io
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
for _path in (str(ROOT / "src"), str(ROOT / "scripts" / "build"), str(ROOT / "tests")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

from setup_native import NO_WINDOW, POWERSHELL, source  # noqa: E402

INSTALL_PS1 = (ROOT / "src" / "setup" / "python" / "install.ps1").read_text(encoding="utf-8")
BOOTSTRAP = (ROOT / "scripts" / "bootstrap.ps1").read_text(encoding="utf-8")
VARIABLE = "CODEX_AUTO_RESUME_PROGRESS_LINES"


def _lift(start: str, end: str, text: str = INSTALL_PS1) -> str:
    first = text.index(start)
    return text[first:text.index(end, first)]


VOICE = ("[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false\n"
         "function Step { param([string]$m) Write-Host ('  ' + $m) }\n"
         "function Ok   { param([string]$m) Write-Host ('  [ok] ' + $m) }\n"
         "function Warn { param([string]$m) Write-Host ('  [!]  ' + $m) }\n"
         "function Fail { param([string]$m) Write-Host ('  [x]  ' + $m) }\n")
PROGRESS = _lift("function Progress {", "\n}\n") + "\n}\n" if "function Progress {" in INSTALL_PS1 else ""


def _probe(script: str, environment: dict | None = None) -> subprocess.CompletedProcess:
    with tempfile.TemporaryDirectory(prefix="installer-progress-ps-") as name:
        path = Path(name) / "probe.ps1"
        path.write_text(VOICE + script, encoding="utf-8-sig")
        env = {key: value for key, value in os.environ.items() if key != VARIABLE}
        env.update(environment or {})
        return subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File",
                               str(path)], capture_output=True, text=True, encoding="utf-8", errors="replace",
                              timeout=180, creationflags=NO_WINDOW, env=env)


def _progress_lines(output: str) -> list:
    return [line.strip() for line in output.splitlines() if line.strip().startswith("progress: ")]


@unittest.skipUnless(POWERSHELL.is_file(), "needs Windows PowerShell")
class ScriptTests(unittest.TestCase):
    def setUp(self):
        self.temp = Path(tempfile.mkdtemp(prefix="installer-progress-tree-"))
        self.addCleanup(shutil.rmtree, self.temp, True)

    def run_lifted(self, body: str, asked: bool) -> subprocess.CompletedProcess:
        environment = {VARIABLE: "1"} if asked else {}
        gate = _lift("$script:ProgressLines = $env:", "\n\n")
        result = _probe(PROGRESS + gate + "\n" + body, environment)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        return result

    def test_progress_says_nothing_unless_the_window_asked(self):
        body = ("Progress 'files' 1 4\nProgress 'files' 4 4\n"
                "Write-Host ('left: [' + $env:CODEX_AUTO_RESUME_PROGRESS_LINES + ']')\n")
        quiet = self.run_lifted(body, asked=False)
        self.assertEqual(_progress_lines(quiet.stdout), [])
        asked = self.run_lifted(body, asked=True)
        self.assertEqual(_progress_lines(asked.stdout), ["progress: files 1/4", "progress: files 4/4"])
        self.assertIn("left: []", asked.stdout, "read once, and taken out of what this run starts")

    def test_at_most_one_line_a_percent(self):
        asked = self.run_lifted("foreach ($i in 1..1000) { Progress 'files' $i 1000 }\n", asked=True)
        lines = _progress_lines(asked.stdout)
        self.assertLessEqual(len(lines), 100)
        self.assertEqual(lines[0], "progress: files 10/1000")
        self.assertEqual(lines[-1], "progress: files 1000/1000")

    def make_payload(self) -> Path:
        payload = self.temp / "payload"
        for relative in ("app/src/pkg/a.py", "app/src/pkg/b.py", "app/scripts/plugin_setup.py", "runtime/python.exe",
                         "runtime/Lib/x.pyc"):
            path = payload / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(relative, encoding="utf-8")
        (payload / "app" / "empty").mkdir()
        hidden = payload / "app" / ".hidden"
        hidden.write_text("hidden", encoding="utf-8")
        subprocess.run(["attrib", "+h", str(hidden)], check=True, creationflags=NO_WINDOW)
        return payload

    def copy_body(self, payload: Path, home: Path) -> str:
        functions = _lift("function Get-PayloadTree", "function Invoke-Setup")
        copy = _lift("        $copying = @()", "    } catch {")
        return (functions + "\n$Payload = '%s'\n" % payload +
                "$pairs = @(@{ src = 'app'; dst = '%s' }, @{ src = 'runtime'; dst = '%s' })\n"
                % (home / "app", home / "runtime") + "try {\n" + copy + "} catch { Write-Host ('failed: ' + $_); exit 3 }\n")

    def test_the_copy_counts_every_file_and_copies_what_the_whole_tree_did(self):
        payload = self.make_payload()
        for asked in (False, True):
            home = self.temp / ("home-%s" % asked)
            result = self.run_lifted(self.copy_body(payload, home), asked=asked)
            with self.subTest(asked=asked):
                copied = sorted(str(path.relative_to(home)) for path in home.rglob("*"))
                expected = sorted(str(path.relative_to(payload)) for path in payload.rglob("*"))
                self.assertEqual(copied, expected, "every file and folder, the hidden file and the empty folder too")
                self.assertEqual((home / "runtime" / "Lib" / "x.pyc").read_text(encoding="utf-8"), "runtime/Lib/x.pyc")
                lines = _progress_lines(result.stdout)
                if asked:
                    self.assertEqual(lines, ["progress: files %d/6" % done for done in range(1, 7)])
                else:
                    self.assertEqual(lines, [])

    def test_a_failed_copy_still_reaches_the_rollback(self):
        payload = self.make_payload()
        home = self.temp / "home"
        (home / "app").mkdir(parents=True)
        # A folder where a file is to go: the copy of that file fails, and the catch around it runs.
        (home / "app" / "src" / "pkg" / "a.py").mkdir(parents=True)
        result = _probe(PROGRESS + self.copy_body(payload, home))
        self.assertEqual(result.returncode, 3, result.stdout + result.stderr)

    def test_the_removal_counts_each_entry_and_each_folder(self):
        functions = (_lift("function Resolve-Canonical", "function Get-Edition") +
                     _lift("function Remove-OwnedItem", "function Get-PayloadTree"))
        removal = _lift("    $stuck = @()", "    if ($stuck.Count -gt 0)")
        for asked in (False, True):
            home = self.temp / ("installed-%s" % asked)
            for relative in ("app/src/a.py", "app/scripts/b.py", "app/README.txt", "runtime/python.exe"):
                path = home / relative
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("x", encoding="utf-8")
            body = (functions + "\n$OwnedHome = '%s'\n$AppDir = '%s'\n$RunDir = '%s'\n" % (home, home / "app", home / "runtime")
                    + removal + "Write-Host ('stuck: ' + $stuck.Count)\n")
            result = self.run_lifted(body, asked=asked)
            with self.subTest(asked=asked):
                self.assertIn("stuck: 0", result.stdout)
                self.assertFalse((home / "app").exists())
                self.assertFalse((home / "runtime").exists())
                lines = _progress_lines(result.stdout)
                self.assertEqual(lines, ["progress: remove_files %d/6" % done for done in range(1, 7)] if asked else [])

    def test_setup_and_the_health_check_alone_are_asked_to_count(self):
        app = self.temp / "app"
        (app / "scripts").mkdir(parents=True)
        # A stand-in setup that says which command it ran and whether it was asked to count.
        (app / "scripts" / "plugin_setup.py").write_text(
            "import os, sys\nprint(sys.argv[1] + ' ' + os.environ.get('%s', '-'))\n" % VARIABLE, encoding="utf-8")
        function = _lift("function Invoke-Setup", "\nfunction ")
        body = (function + "\n$AppDir = '%s'\n$Python = '%s'\n" % (app, sys.executable) +
                "foreach ($command in @('setup', 'doctor', 'stop', 'watcher-running')) { $null = Invoke-Setup @($command) }\n"
                "Write-Host ('after: [' + $env:CODEX_AUTO_RESUME_PROGRESS_LINES + ']')\n")
        asked = self.run_lifted(body, asked=True)
        self.assertIn("setup 1", asked.stdout)
        self.assertIn("doctor 1", asked.stdout)
        self.assertIn("stop -", asked.stdout)
        self.assertIn("watcher-running -", asked.stdout)
        self.assertIn("after: []", asked.stdout)
        quiet = self.run_lifted(body, asked=False)
        for command in ("setup", "doctor", "stop", "watcher-running"):
            self.assertIn("%s -" % command, quiet.stdout)

    def test_the_plugin_s_three_commands_are_counted_in_order(self):
        step = _lift("    Step 'Registering the Codex plugin'", "    Step 'Setting up the watcher'")
        marks = [step.index("Progress 'plugin' %d 3" % done) for done in (1, 2, 3)]
        self.assertEqual(marks, sorted(marks))
        self.assertLess(step.index("'marketplace', 'add'"), marks[0])
        self.assertLess(step.index("'marketplace', 'upgrade'"), marks[1])
        self.assertLess(marks[1], step.index("@('plugin', 'add'"))
        self.assertLess(step.index("Ok 'Codex plugin installed'"), marks[2])

    def test_the_variable_is_read_after_the_outside_gate_and_taken_out(self):
        gate = INSTALL_PS1.index("if ($null -ne $outsideCode) { exit $outsideCode }")
        read = INSTALL_PS1.index("$script:ProgressLines = $env:%s -ceq '1'" % VARIABLE)
        cleared = INSTALL_PS1.index("$env:%s = $null" % VARIABLE, read)
        self.assertLess(gate, read)
        self.assertLess(cleared - read, 120)
        self.assertLess(cleared, INSTALL_PS1.index("Step 'Copying the program files into place'"))

    def test_the_bootstrap_passes_the_request_to_the_installer_alone(self):
        read = BOOTSTRAP.index("$progressLines = $env:%s -ceq '1'" % VARIABLE)
        cleared = BOOTSTRAP.index("$env:%s = $null" % VARIABLE, read)
        self.assertLess(cleared - read, 120)
        self.assertLess(cleared, BOOTSTRAP.index("Get-PluginVersion\n"), "before anything is started")
        given = BOOTSTRAP.index("if ($progressLines) { $env:%s = '1' }" % VARIABLE)
        self.assertEqual(BOOTSTRAP[given:].splitlines()[1].strip(), "& $installer @arguments")
        self.assertEqual(BOOTSTRAP.count("$env:%s = '1'" % VARIABLE), 1)
        # Its own one count is the archive's bytes (tests/test_bootstrap_streamed_download.py): that line alone, and
        # only for the archive, only when the window asked.
        self.assertEqual(BOOTSTRAP.count("progress: "), BOOTSTRAP.count("progress: download "))
        self.assertEqual(BOOTSTRAP.count("Write-Host ('  progress: download '"), 1)
        self.assertEqual(BOOTSTRAP.count("-Count:$progressLines"), 1)
        self.assertIn("Get-Remote -Uri ($base + $name) -OutFile $zip -What 'The archive' -Count:$progressLines\n",
                      BOOTSTRAP)


class PythonTests(unittest.TestCase):
    def test_a_progress_line_only_when_asked(self):
        from codex_auto_resume.commands import base
        for value, expected in ((None, ""), ("0", ""), ("1", "progress: setup 2/7\n")):
            environment = {key: item for key, item in os.environ.items() if key != VARIABLE}
            if value is not None:
                environment[VARIABLE] = value
            with mock.patch.dict(os.environ, environment, clear=True):
                said = io.StringIO()
                with contextlib.redirect_stdout(said):
                    base.progress("setup", 2, 7)
                    base.progress("setup", 1, 0)
                self.assertEqual(said.getvalue(), expected, value)

    def counted(self, text: str, function: str, step: str, constant: str) -> list:
        start = text.index("def %s(" % function)
        body = text[start:text.index("\ndef ", start + 1)]
        return [int(done) for done in re.findall(r'progress\("%s", (\d+), %s\)' % (step, constant), body)]

    def test_setup_counts_each_of_its_steps_once_in_order(self):
        text = (ROOT / "scripts" / "plugin_setup.py").read_text(encoding="utf-8")
        total = int(re.search(r"^SETUP_STEPS = (\d+)$", text, re.M).group(1))
        self.assertEqual(self.counted(text, "cmd_setup", "setup", "SETUP_STEPS"), list(range(1, total + 1)))
        body = text[text.index("def cmd_setup("):]
        self.assertLess(body.index("start_watcher(home)"), body.index('progress("setup", %d' % total),
                        "the watcher is counted once it is started, not before")

    def test_the_health_check_counts_each_of_its_checks_once_in_order(self):
        text = (ref26.source("src/codex_auto_resume") / "commands" / "status.py").read_text(encoding="utf-8")
        total = int(re.search(r"^DOCTOR_CHECKS = (\d+)$", text, re.M).group(1))
        self.assertEqual(self.counted(text, "cmd_doctor", "check", "DOCTOR_CHECKS"), list(range(1, total + 1)))

    def test_the_watcher_never_inherits_the_request(self):
        import importlib.util
        spec = importlib.util.spec_from_file_location("plugin_setup_progress", ROOT / "scripts" / "plugin_setup.py")
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        with tempfile.TemporaryDirectory() as name:
            home = Path(name)
            started = {}

            class App:
                def __init__(self, *arguments, **keywords):
                    pass

                def watcher_running(self):
                    return False

            def popen(*arguments, **keywords):
                started.update(keywords)
                return object()

            with mock.patch.dict(os.environ, {VARIABLE: "1"}), \
                    mock.patch.object(module, "App", App), \
                    mock.patch.object(module, "python_for_watcher", return_value=Path(name) / "pythonw.exe"), \
                    mock.patch.object(module.subprocess, "Popen", side_effect=popen), \
                    mock.patch.object(module.control, "await_watcher", return_value={"state": "running"}):
                self.assertEqual(module.start_watcher(home), "running")
        self.assertIn("env", started)
        self.assertNotIn(VARIABLE, started["env"])
        self.assertIn("PATH", {key.upper() for key in started["env"]}, "the rest of the environment is kept")


class RouteTests(unittest.TestCase):
    def test_the_variable_is_one_name_everywhere(self):
        self.assertIn('pub const VARIABLE: &str = "%s";' % VARIABLE, source("progress"))
        from codex_auto_resume.commands import base
        self.assertEqual(base.PROGRESS_LINES, VARIABLE)
        self.assertIn("$env:%s -ceq '1'" % VARIABLE, INSTALL_PS1)
        self.assertIn("$env:%s -ceq '1'" % VARIABLE, BOOTSTRAP)

    def test_a_setup_program_asks_only_for_its_window(self):
        setup = source("install")
        self.assertIn("environment(std::env::vars_os(), out.window(), out.confirmation.as_ref())", setup)
        self.assertRegex(setup, r"!\[VARIABLE, ANSWERED, CONFIRM\]\s*\.iter\(\)\s*"
                                r"\.any\(\|name\| key\.eq_ignore_ascii_case\(name\)\)")
        self.assertRegex(setup, r'if window \{\s+env.push\(\(VARIABLE.into\(\), "1".into\(\)\)\);')
        # An answer about the sign-in goes along only where the window showed the question: a first installation.
        self.assertIn('Some(Confirmation::SignIn) => env.push((ANSWERED.into(), "1".into())),', setup)
        self.assertEqual(setup.split("#[cfg(test)]")[0].count("ANSWERED.into()"), 1)
        self.assertRegex(source("carrier"), r"if flow.mode == crate::Mode::Install && !flow.upgrade\(\) \{\s+Some\(Confirmation::SignIn\)")

    def test_the_dashboard_s_update_asks_only_for_its_window_and_keeps_no_progress_line(self):
        dashboard = source("bootstrap", "window")
        request = 'env.push((progress::VARIABLE.into(), "1".into()));'
        self.assertEqual(dashboard.count(request), 1)
        self.assertIn(request, dashboard.split("if let Some(token) = token {")[1].split("}")[0])
        self.assertRegex(dashboard, r'if counted\(line\).is_none\(\) \{\s+keep\(printed, line\)\s+\}\s+self.window.line\(line\);')

    def test_the_uninstall_from_settings_asks_for_its_window(self):
        self.assertIn('(crate::progress::VARIABLE, "1".into())', source("remove"))
