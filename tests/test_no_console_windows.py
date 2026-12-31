"""Nothing the product starts may put a console window on the screen.

Measured on Windows 11 on 2026-09-26: a console program started plainly by a process with no
console of its own - pythonw.exe, the settings window, a DETACHED_PROCESS child, anything WMI
creates - gets a new console window, and a person sees it (a Windows Terminal window, where
that is the default terminal). Started with CREATE_NO_WINDOW - in C#, UseShellExecute=false
and CreateNoWindow=true - it gets a console with no window at all, and everything it starts
plainly shares that console and shows nothing either. The watcher, the tray icon, the cards and
the notification button all run under pythonw.exe, so one plain start of git, PowerShell or
python.exe anywhere beneath them is a window on the maintainer's screen, and the maintainer never wants
one.

So, over the shipped programs and launchers:

* PythonStartTests - every subprocess start passes CREATE_NO_WINDOW, or is one of the three
  DETACHED starts of pythonw.exe (a GUI program: Windows makes no console for it) running the
  product's own launcher, so no Python child runs foreign code under pythonw; no shell; no
  os.system, os.popen, os.startfile, os.spawn*, os.exec* or Win32 CreateProcess/ShellExecute;
  and the interpreter those starts and every registration name is pythonw.exe or nothing.
* StdlibTests - no standard-library module that starts a program by itself: `platform`
  (uname() and all that is built on it fall back to `cmd /c ver`), `multiprocessing`,
  `webbrowser`, `pydoc`.
* WindowStartTests - the Rust windows use only the platform starter, with CREATE_NO_WINDOW.
* PowerShellTests - in the PowerShell the product runs, no Start-Process without -NoNewWindow
  or -WindowStyle Hidden, and none of the other ways to open a console.
* SetupStartTests - the native carrier is a GUI process. Its builder and children get no console window.
* LiveChainTests - under pythonw, two real chains: `pwsh.run` (PowerShell with CREATE_NO_WINDOW
  starting python.exe with `&` and with Start-Process -NoNewWindow, as the bootstrap and the
  installer do), and the Codex adapter's own `codex queue --help`, with a stand-in that starts a
  program plainly, as codex starts its tools. Every leaf must have a console and no window.
  Temporary folders only: nothing is installed or registered, and no real home is read.
"""
from __future__ import annotations

import ast
from collections import namedtuple
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
for _path in (str(HERE), str(ROOT / "src")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

import rustscan  # noqa: E402
import srcscan  # noqa: E402
from codex_auto_resume import config, control, startup  # noqa: E402
from codex_auto_resume.win import kernel  # noqa: E402

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
SPAWNERS = {"Popen", "run", "call", "check_call", "check_output"}
# subprocess functions that always go through a shell.
SHELL_OUTS = {"getoutput", "getstatusoutput"}
OS_STARTERS = re.compile(r"(system|popen|startfile|spawn[lv]p?e?|exec[lv]p?e?|posix_spawnp?)\Z")
OTHER_STARTERS = {"create_subprocess_exec", "create_subprocess_shell", "CreateProcessW", "CreateProcessA",
                  "CreateProcessAsUserW", "ShellExecuteW", "ShellExecuteA", "ShellExecuteExW", "WinExec"}
# Flags that make Windows ignore CREATE_NO_WINDOW when they are given with it.
VOIDING = re.compile(r"DETACHED_PROCESS|CREATE_NEW_CONSOLE")

def _app_trees() -> tuple:
    """scripts/build/make_release.py's APP_TREES, read rather than imported: the scan reaches exactly
    what the release copies, and a tree added there is scanned without an edit here."""
    tree = ast.parse((ROOT / "scripts" / "build" / "make_release.py").read_text(encoding="utf-8"))
    for node in tree.body:
        if isinstance(node, ast.Assign) and any(getattr(target, "id", None) == "APP_TREES"
                                                for target in node.targets):
            return tuple(ast.literal_eval(node.value))
    raise AssertionError("scripts/build/make_release.py no longer names APP_TREES")


def _tracked(*paths) -> tuple:
    listing = subprocess.run(["git", "-C", str(ROOT), "ls-files", "-z", "--", *paths],
                             capture_output=True, timeout=120, creationflags=NO_WINDOW)
    if listing.returncode != 0:
        raise AssertionError("git ls-files failed: %s" % listing.stderr.decode("utf-8", "replace"))
    return tuple(sorted(name for name in listing.stdout.decode("utf-8").split("\0") if name and not name.startswith("scripts/build/")))


def _advanced_trees() -> tuple:
    """What `make_release.py --edition advanced` adds (ADVANCED_TREES): the package and its skill,
    under advanced/. The rule is the same in both editions, so the scan is too; the names are read
    from the build script, which spells each of them as "src/advanced/<kind>/" + a constant."""
    source = (ROOT / "scripts" / "build" / "make_release.py").read_text(encoding="utf-8")
    trees = tuple(sorted(set(re.findall(r'"(src/advanced/(?:src|skills|gui))/"', source))))
    if "src/advanced/src" not in trees:
        raise AssertionError("scripts/build/make_release.py no longer adds src/advanced/src to the advanced edition")
    return trees


# Listed once, at collection, before any test patches subprocess (srcscan does the same).
APP_TREES = _app_trees()
ADVANCED_TREES = _advanced_trees()
SHIPPED = tuple(srcscan.with_python(_tracked(*APP_TREES) + _tracked(*ADVANCED_TREES), standard=True, advanced=True))
SHIPPED_PY = tuple(name for name in SHIPPED if name.endswith(".py"))
# The installer ships beside the payload (make_release.LAUNCHER_FILES), and bootstrap.ps1 in it.
POWERSHELL = tuple(name for name in SHIPPED + _tracked("src/setup/python") if name.endswith(".ps1"))
CMD = tuple(name for name in _tracked("src/setup/python") if name.endswith((".cmd", ".bat")))


def _read(name: str) -> str:
    return srcscan.source(name).read_text(encoding="utf-8")


def _parse(name: str) -> ast.Module:
    return ast.parse(_read(name), filename=name)


TREES = {name: _parse(name) for name in SHIPPED_PY}


def _bound(tree, module: str):
    """The names `module` is bound to in a file, and the names imported from it."""
    modules, members = set(), {}
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            modules.update(alias.asname or alias.name for alias in node.names if alias.name == module)
        elif isinstance(node, ast.ImportFrom) and node.module == module and not node.level:
            members.update({alias.asname or alias.name: alias.name for alias in node.names})
    return modules, members


def _named(node, modules, members):
    """The function of `module` a node names (`subprocess.run`, `S.Popen`, `run`), or None."""
    if isinstance(node, ast.Attribute) and isinstance(node.value, ast.Name) and node.value.id in modules:
        return node.attr
    if isinstance(node, ast.Name) and node.id in members:
        return members[node.id]
    return None


Start = namedtuple("Start", "file qualname line call function")


def _parents(tree) -> dict:
    return {id(child): node for node in ast.walk(tree) for child in ast.iter_child_nodes(node)}


def _enclosing(tree, node, parents):
    """The innermost function holding `node`, or the module."""
    while id(node) in parents:
        node = parents[id(node)]
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            return node
    return tree


def _scan():
    """Every subprocess start in the shipped Python, and every reference to a starter that the
    scan could not follow to its call."""
    starts, unfollowed = [], []
    for name, tree in TREES.items():
        modules, members = _bound(tree, "subprocess")
        if not modules and not members:
            continue
        names, parents = srcscan.qualnames(tree), _parents(tree)
        calls = [node for node in ast.walk(tree) if isinstance(node, ast.Call)]
        called = {id(call.func) for call in calls}
        for call in calls:
            if _named(call.func, modules, members) in SPAWNERS | SHELL_OUTS:
                starts.append(Start(name, names[call], call.lineno, call, _enclosing(tree, call, parents)))
        # A starter held in a name and called through it (`runner = runner or subprocess.run`):
        # the calls of that name in the same function are starts too. Anything else - a starter
        # passed along, stored, returned - is a start this scan cannot see, and fails.
        for node in ast.walk(tree):
            if _named(node, modules, members) not in SPAWNERS | SHELL_OUTS or id(node) in called:
                continue
            function = _enclosing(tree, node, parents)
            holders = [assign for assign in ast.walk(function) if isinstance(assign, ast.Assign)
                       and any(inner is node for inner in ast.walk(assign.value))
                       and all(isinstance(target, ast.Name) for target in assign.targets)]
            if not holders:
                unfollowed.append("%s:%d" % (name, node.lineno))
                continue
            held = {target.id for assign in holders for target in assign.targets}
            starts.extend(Start(name, names[call], call.lineno, call, function)
                          for call in ast.walk(function) if isinstance(call, ast.Call)
                          and isinstance(call.func, ast.Name) and call.func.id in held)
    return starts, unfollowed


def _keyword(call, name):
    return next((keyword.value for keyword in call.keywords if keyword.arg == name), None)


def _assigned(function, name):
    """The values assigned to a local name in a function."""
    return [node.value for node in ast.walk(function) if isinstance(node, ast.Assign)
            and any(isinstance(target, ast.Name) and target.id == name for target in node.targets)]


def _argv(start):
    """The argument list a start is given, followed through one local name."""
    argv = start.call.args[0] if start.call.args else _keyword(start.call, "args")
    if isinstance(argv, ast.Name):
        values = _assigned(start.function, argv.id)
        argv = values[0] if len(values) == 1 else argv
    while isinstance(argv, ast.BinOp):                 # [interpreter, script] + list(command)
        argv = argv.left
    return argv


class PythonStartTests(unittest.TestCase):
    # The only starts without CREATE_NO_WINDOW: the watcher, started detached so it outlives
    # whatever started it. Detached is safe only for pythonw.exe, a GUI program, which gets no
    # console at all; a detached python.exe would have none to hand down, and everything it
    # started plainly would open a window. Each must name its interpreter through one of
    # INTERPRETERS, all of which are pythonw.exe or refuse, and must run the product's own
    # launcher or entry point, never code from anywhere else.
    DETACHED = {
        ("src/codex_auto_resume/control/watcher.py", "WatcherMixin._launch_watcher"):
            "Start watcher, from the window, the panel and the command line",
        ("scripts/plugin_setup.py", "start_watcher"): "setup and enable, from the installer and the skill",
        ("scripts/watcher_launcher.py", "_relaunch_once"):
            "the launcher again, once, when the state is newer than its engine",
        # v0.6.19-beta.3: the one start of themselves a pythonw.exe entry point makes when Windows started it with
        # remote debugging on (PEP 768) - a sign-in or notification-button value an older version wrote.
        ("scripts/watcher_launcher.py", "_again_without_remote_debug"):
            "the launcher again, once, with remote debugging off",
        # v0.6.23: a launcher that a program on a chosen Python started goes back under the bundled pythonw.exe; and the
        # Python choice's own restart of the watcher, on that same pythonw.exe, through its launcher.
        ("scripts/watcher_launcher.py", "_again_under_bundled"): "the launcher again, once, under the bundled runtime",
        ("src/advanced/src/codex_auto_resume_advanced/control/pythons.py", "restart_watcher"):
            "the watcher started again, on the bundled pythonw.exe, after a Python was chosen or taken back",
        ("src/codex_auto_resume/startup.py", "again_without_remote_debug"):
            "src/auto_resume.py or setup again, once, with remote debugging off",
    }
    INTERPRETERS = {"startup.python_launcher()", "python_for_watcher(home)",
                    "Path(sys.executable).resolve().with_name('pythonw.exe')",
                    # v0.6.23: the bundled runtime's own pythonw.exe, named because the process asking may be on a chosen one.
                    "home / 'runtime' / 'pythonw.exe'", "home / chosen_runtime.BUNDLED / 'pythonw.exe'"}
    OWN_CODE = ("entry", "LAUNCHER_NAME", "__file__", "script")

    @classmethod
    def setUpClass(cls):
        cls.starts, cls.unfollowed = _scan()

    def test_the_scan_reaches_what_the_release_ships(self):
        for name in ("src/codex_auto_resume/pwsh.py", "src/codex_auto_resume/codex/transport.py",
                     "scripts/plugin_setup.py", "scripts/watcher_launcher.py", "scripts/promote.py"):
            self.assertIn(name, SHIPPED_PY)
        found = {(start.file, start.qualname) for start in self.starts}
        for site in (("src/codex_auto_resume/compat/evaluator.py", "run_refresh"),   # through `runner`
                     ("src/codex_auto_resume/ui/tray/dashboard.py", "open_dashboard"),
                     ("src/codex_auto_resume/codex/appserver.py", "Protocol.__enter__"),
                     ("scripts/promote.py", "git")):
            self.assertIn(site, found)
        self.assertGreaterEqual(len(self.starts), 20)

    def test_every_start_can_be_followed(self):
        self.assertEqual(self.unfollowed, [])

    def test_every_start_gets_a_hidden_console_or_is_a_listed_detached_start(self):
        offenders = []
        for start in self.starts:
            flags = _keyword(start.call, "creationflags")
            if flags is None:
                offenders.append("%s:%d passes no creationflags" % (start.file, start.line))
                continue
            text = ast.unparse(flags)
            if "NO_WINDOW" in text:
                if VOIDING.search(text):
                    offenders.append("%s:%d: %s voids CREATE_NO_WINDOW" % (start.file, start.line, text))
            elif (start.file, start.qualname) not in self.DETACHED:
                offenders.append("%s:%d (%s) starts a program without CREATE_NO_WINDOW"
                                 % (start.file, start.line, start.qualname))
        self.assertEqual(offenders, [], "\n".join(offenders))

    def test_no_start_goes_through_a_shell(self):
        offenders = ["%s:%d" % (start.file, start.line) for start in self.starts
                     if _keyword(start.call, "shell") is not None
                     and not (isinstance(_keyword(start.call, "shell"), ast.Constant)
                              and _keyword(start.call, "shell").value is False)]
        offenders += ["%s:%d uses subprocess.%s" % (start.file, start.line, start.call.func.attr)
                      for start in self.starts if getattr(start.call.func, "attr", None) in SHELL_OUTS]
        self.assertEqual(offenders, [])

    def test_the_detached_starts_are_pythonw_running_the_products_own_code(self):
        detached = {}
        for start in self.starts:
            flags = _keyword(start.call, "creationflags")
            if flags is not None and "NO_WINDOW" not in ast.unparse(flags):
                detached[(start.file, start.qualname)] = start
        self.assertEqual(set(detached), set(self.DETACHED), "a stale entry, or a new detached start")
        for site, start in detached.items():
            with self.subTest(site=site):
                source = ast.unparse(start.function)
                self.assertIn("DETACHED_PROCESS", source)
                self.assertNotIn("CREATE_NEW_CONSOLE", source)
                argv = _argv(start)
                self.assertIsInstance(argv, ast.List, ast.unparse(argv))
                self.assertEqual(ast.unparse(argv.elts[0]), "str(interpreter)")
                chosen = {ast.unparse(value) for value in _assigned(start.function, "interpreter")}
                self.assertTrue(chosen and chosen <= self.INTERPRETERS, chosen)
                # Remote debugging off right after the interpreter (PEP 768; tests/test_remote_debug_off.py).
                self.assertIn("NO_REMOTE_DEBUG", ast.unparse(argv.elts[1]))
                self.assertTrue(any(word in ast.unparse(argv.elts[2]) for word in self.OWN_CODE),
                                ast.unparse(argv.elts[2]))

    def test_the_no_window_constant_is_the_one_windows_defines(self):
        if os.name == "nt":
            self.assertEqual(kernel.NO_WINDOW, 0x08000000)
            self.assertEqual(kernel.NO_WINDOW, subprocess.CREATE_NO_WINDOW)

    def test_nothing_starts_a_program_any_other_way(self):
        offenders = []
        for name, tree in TREES.items():
            modules, members = _bound(tree, "os")
            for node in ast.walk(tree):
                called = _named(node, modules, members)
                if called and OS_STARTERS.match(called):
                    offenders.append("%s:%d os.%s" % (name, node.lineno, called))
                if isinstance(node, ast.Attribute) and node.attr in OTHER_STARTERS:
                    offenders.append("%s:%d %s" % (name, node.lineno, node.attr))
                if isinstance(node, ast.Constant) and node.value in OTHER_STARTERS:
                    offenders.append("%s:%d %r" % (name, node.lineno, node.value))
        self.assertEqual(offenders, [])


class InterpreterTests(unittest.TestCase):
    """What Windows starts on its own - the Run value, the protocol handler, the Start Menu entry
    - and the detached watcher are pythonw.exe or nothing. A Run value cannot carry
    CREATE_NO_WINDOW, and until this release a missing pythonw.exe silently put python.exe there,
    whose console window would have stayed for the whole session."""

    def interpreter_folder(self, *names):
        folder = Path(self.enterContext(tempfile.TemporaryDirectory()))
        for name in names:
            (folder / name).write_bytes(b"")
        return folder

    def test_python_launcher_is_pythonw_or_refuses(self):
        folder = self.interpreter_folder("python.exe")
        with mock.patch.object(startup.sys, "executable", str(folder / "python.exe")):
            for build in (startup.python_launcher,
                          lambda: startup.command_line(folder / "entry.py", folder),
                          lambda: startup.protocol_command_line(folder / "entry.py", folder)):
                with self.assertRaises(startup.StartupError):
                    build()
        (folder / "pythonw.exe").write_bytes(b"")
        with mock.patch.object(startup.sys, "executable", str(folder / "python.exe")):
            self.assertEqual(startup.python_launcher(), (folder / "pythonw.exe").resolve())
            for command in (startup.command_line(folder / "entry.py", folder),
                            startup.protocol_command_line(folder / "entry.py", folder)):
                self.assertEqual(Path(startup.parse_command(command)[0]).name.lower(), "pythonw.exe")

    def test_start_watcher_starts_nothing_without_pythonw(self):
        folder = self.interpreter_folder("python.exe")
        home = Path(self.enterContext(tempfile.TemporaryDirectory()))
        (home / "watcher-launcher.py").write_text("# launcher\n", encoding="utf-8")
        panel = control.Control(config.Paths(home))
        with mock.patch.object(startup.sys, "executable", str(folder / "python.exe")), \
                mock.patch.object(control.Control, "watcher_running", return_value=False), \
                mock.patch("codex_auto_resume.win.homelock.INSTALL_LOCK",
                           "Local\\CodexAutoResume.Install.test-%d" % os.getpid()), \
                mock.patch("subprocess.Popen") as popen:
            # The installer's lock under a name of the test's own: no installation refuses it first.
            with self.assertRaises(control.ControlError) as refused:
                panel.start_watcher()
        self.assertEqual(refused.exception.code, "not_installed")
        popen.assert_not_called()


class StdlibTests(unittest.TestCase):
    # Standard-library modules that start a program by themselves, and why none may be imported
    # by anything the release ships. Every other module the product loads was read for this on
    # 3.13.15 (the bundled runtime until v0.6.19-beta.3) and starts nothing on Windows.
    BANNED = {
        "platform": "uname() - and version(), release(), machine(), system(), node(), platform() and "
                    "win32_ver(), which are built on it - asks WMI and, when that fails, runs `cmd /c "
                    "ver` with shell=True; sys.getwindowsversion() and the environment answer both",
        "multiprocessing": "every worker is sys.executable, started by it: pythonw.exe under the watcher",
        "concurrent.futures.process": "ProcessPoolExecutor is multiprocessing",
        "webbrowser": "runs $BROWSER with Popen and no flags; open a URL with os.startfile, which is "
                      "the shell and needs a listed reason here",
        "pydoc": "its pager is `more`, through os.popen",
    }

    def test_no_shipped_file_imports_a_module_that_starts_programs(self):
        offenders = []
        for name, tree in TREES.items():
            for node in ast.walk(tree):
                if isinstance(node, ast.Import):
                    targets = [alias.name for alias in node.names]
                elif isinstance(node, ast.ImportFrom) and not node.level and node.module:
                    targets = [node.module] + ["%s.%s" % (node.module, alias.name) for alias in node.names]
                else:
                    continue
                for target in targets:
                    for banned in self.BANNED:
                        if target == banned or target.startswith(banned + "."):
                            offenders.append("%s:%d imports %s: %s" % (name, node.lineno, target,
                                                                      self.BANNED[banned]))
                if any(alias.name == "ProcessPoolExecutor" for alias in node.names):
                    offenders.append("%s:%d ProcessPoolExecutor" % (name, node.lineno))
        self.assertEqual(offenders, [], "\n".join(offenders))

    @unittest.skipUnless(sys.platform == "win32", "Windows versions")
    def test_diagnostics_says_what_platform_would_have_said(self):
        import platform
        from codex_auto_resume import diagnostics
        system = diagnostics._system()
        self.assertEqual(system["windows"], platform.version())
        self.assertEqual(system["machine"], platform.machine())


def _without_comments(text: str) -> str:
    text = re.sub(r"<#.*?#>", "", text, flags=re.S)
    return "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("#"))


def _statements(text: str) -> list:
    """PowerShell lines with their backtick continuations joined."""
    return re.sub(r"`\r?\n", " ", _without_comments(text)).splitlines()


class PowerShellTests(unittest.TestCase):
    """`&` and a plain command line share the console of the PowerShell running them: the
    installer's own window, or the windowless console of a powershell started with
    CREATE_NO_WINDOW (pwsh.run, the window's Update and Repair, the compatibility refresh).
    Start-Process makes a new console unless it is told not to, and the rest below always do."""

    FORBIDDEN = {
        r"\bInvoke-Item\b": "the shell decides what opens",
        r"\bStart-Job\b": "a new powershell.exe",
        r"Diagnostics\.Process\]::Start": "a start with no window rule",
        r"^\s*(start|saps)\s": "Start-Process by its alias",
        r"\bcmd(\.exe)?\s+/[ck]\s+start\b": "a new console, always",
        r"powershell(\.exe)?['\"]?\s[^\n]*-WindowStyle\s+Hidden": "the window opens, then hides",
    }

    # What makes a Python string constant a PowerShell script: the ones pwsh.run hands to powershell.exe all
    # carry one of these. (The process inventory was one too, until v0.6.24 read it through Toolhelp.)
    POWERSHELL_TEXT = re.compile(r"\$env:|\$ErrorActionPreference|Add-Type|Get-CimInstance|New-Object|"
                                 r"\[Console\]|Start-Process")

    def texts(self):
        found = {name: _read(name) for name in POWERSHELL}
        for name, tree in TREES.items():
            pieces = [value for _, value in srcscan.string_constants(tree) if self.POWERSHELL_TEXT.search(value)]
            if pieces:
                found[name] = "\n".join(pieces)
        return found

    def test_the_scripts_inside_the_package_are_read_too(self):
        texts = self.texts()
        for name in ("src/codex_auto_resume/notify.py", "src/codex_auto_resume/shortcut.py"):
            self.assertIn(name, texts)

    def test_the_scan_reads_the_bootstrap_and_the_installer(self):
        self.assertIn("scripts/bootstrap.ps1", POWERSHELL)
        self.assertIn("src/setup/python/install.ps1", POWERSHELL)
        self.assertIn("src/setup/python/Install.cmd", CMD)

    # Starts of a Windows program, which gets no console from Windows whichever way it is started, so it goes through
    # the shell: -NoNewWindow would hand it the script's own output handles, and whoever reads them would wait for
    # the program to close. (file, -FilePath as written) -> (what it is, the assignment that says so).
    GUI_STARTS = {
        ("src/setup/python/install.ps1", "$dashboard"):
            ("the Dashboard an update closed, opened again: CodexAutoResumeSettings.exe, built /target:winexe",
             "$dashboard = Join-Path $InstallHome 'CodexAutoResumeSettings.exe'"),
        # v0.6.26: the setup program a verified archive hands over to, which Resolve-SetupProgram holds to the Windows
        # GUI subsystem before it may be started (tests/test_setup_handover.py).
        ("scripts/bootstrap.ps1", "$setupProgram"):
            ("the setup program of a release that hands over: a PE image of the Windows GUI subsystem",
             "$setupProgram = Resolve-SetupProgram -Unpacked $unpacked -Setup $handover.Setup"),
    }

    def test_every_start_process_shares_the_console_or_hides_its_own(self):
        offenders, seen, windowed = [], 0, set()
        for name, text in self.texts().items():
            for line in _statements(text):
                if re.search(r"\bStart-Process\b", line, re.I):
                    seen += 1
                    target = re.search(r"-FilePath\s+(\S+)", line)
                    key = (name, target.group(1) if target else None)
                    if key in self.GUI_STARTS:
                        windowed.add(key)
                        self.assertIn(self.GUI_STARTS[key][1], text, "the target is the Windows program named")
                        self.assertNotRegex(line, r"-NoNewWindow\b|-Redirect", "a Windows program gets no handle of ours")
                        continue
                    if not re.search(r"-NoNewWindow\b|-WindowStyle\s+['\"]?Hidden\b", line, re.I):
                        offenders.append("%s: %s" % (name, line.strip()))
        self.assertGreaterEqual(seen, 1, "install.ps1 starts codex.exe with Start-Process")
        self.assertEqual(offenders, [], "\n".join(offenders))
        self.assertEqual(windowed, set(self.GUI_STARTS), "a Windows program's start is no longer where it was named")

    def test_nothing_else_opens_a_console(self):
        offenders = []
        for name, text in self.texts().items():
            for line in _statements(text):
                for pattern, why in self.FORBIDDEN.items():
                    if re.search(pattern, line, re.I):
                        offenders.append("%s: %s (%s)" % (name, line.strip(), why))
        self.assertEqual(offenders, [], "\n".join(offenders))

    def test_the_installer_commands_start_nothing_in_a_console_of_its_own(self):
        # Install.cmd is the person's own console, by design; `start` would open a second one.
        offenders = []
        for name in CMD:
            for line in _read(name).splitlines():
                code = line.strip()
                if code.lower().startswith(("rem ", "::")):
                    continue
                if re.match(r"(start|cmd(\.exe)?\s+/[ck]\s+start)\b", code, re.I) \
                        or re.search(r"-WindowStyle\s+Hidden", code, re.I):
                    offenders.append("%s: %s" % (name, code))
        self.assertEqual(offenders, [])


class WindowStartTests(unittest.TestCase):
    """All window starts pass through the platform starter, including the two editions' shared code."""

    @classmethod
    def setUpClass(cls):
        crates = ROOT / "src" / "rust" / "crates"
        roots = [crates / name for name in ("car-window", "car-tray", "car-ui", "car-installer")]
        roots.append(ROOT / "src" / "advanced" / "rust" / "crates" / "car-adv-window")
        cls.sources = {
            path.relative_to(crates if path.is_relative_to(crates) else root.parent).as_posix():
            path.read_text(encoding="utf-8") for root in roots for path in rustscan.modules(root / "src")
        }

    def test_the_scan_finds_the_windows_starts(self):
        self.assertEqual({name for name, text in self.sources.items() if "SystemStarter" in text}, {
            "car-installer/src/contracts.rs", "car-installer/src/carrier/tests.rs", "car-installer/src/dashboard.rs",
            "car-installer/src/install.rs",
            "car-window/src/app/replacement.rs", "car-window/src/bootstrap.rs", "car-window/src/bootstrap/scratch.rs",
            "car-window/src/bootstrap/tests.rs", "car-window/src/bridge/process.rs", "car-window/src/maintenance/worker.rs",
        })
        # The scratch host starts test_gui_setup_start's stand-in, and no build that ships holds it.
        self.assertIn("#[cfg(test)]\nmod scratch;", self.sources["car-window/src/bootstrap.rs"].replace("\r\n", "\n"))

    def test_the_window_starts_no_interpreter_and_no_c_sharp_launcher_is_left(self):
        for name, source in self.sources.items():
            with self.subTest(name):
                # The bridge's negative cases feed the old interpreter to the path check.
                if name == "car-window/src/bridge/process.rs":
                    source = source.split("#[cfg(test)]\nmod lifetime {")[0]
                if name == "car-installer/src/render_job/plans.rs":
                    # The test-only composer fixture probes Python, never the shipped renderer.
                    self.assertIn('#[path = "plans.rs"]', self.sources["car-installer/src/render_job/tests.rs"])
                    self.assertIn("#[cfg(test)]\nmod tests;", self.sources["car-installer/src/render_job.rs"])
                    self.assertEqual(source.count('folder.join("python.exe")'), 1)
                    source = source.replace('folder.join("python.exe")', '')
                self.assertNotRegex(source, r'(?i)"pythonw?\.exe"')
        self.assertFalse(any(name.endswith(("McpLauncher.cs", "HookLauncher.cs")) for name in SHIPPED))

    def test_every_console_program_the_window_starts_gets_a_hidden_console(self):
        source = _read("src/rust/crates/car-platform/src/spawn.rs")
        self.assertIn("pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;", source)
        self.assertIn("self.extra_flags | CREATE_NO_WINDOW", source)
        self.assertEqual(source.count("spawn.flags()"), 3)

    def test_the_window_reaches_no_other_process_api(self):
        for name, source in self.sources.items():
            with self.subTest(name):
                if name == "car-adv-window/src/ledger_tests/window.rs":
                    # The memory test runs itself in an isolated process.
                    self.assertEqual(source.count("Command::new"), 1)
                    self.assertIn("Command::new(std::env::current_exe().unwrap())", source)
                    self.assertIn(".creation_flags(0x0800_0000)", source)
                else:
                    self.assertNotIn("Command::new", source)
                self.assertNotRegex(source, "CreateProcess|ShellExecute|AllocConsole|WinExec|CREATE_NEW_CONSOLE|DETACHED_PROCESS")

    def test_the_window_is_a_gui_program_and_the_mcp_launcher_a_console_one(self):
        for crate in ("car-window", "car-tray", "car-adv-window"):
            source = self.sources[crate + "/src/main.rs"]
            self.assertIn('#![windows_subsystem = "windows"]', source)
            self.assertEqual(source.count("windows_subsystem"), 1)
        for main in ("src/rust/crates/car-bin/src/bin/mcp.rs", "src/advanced/rust/crates/car-adv-bin/src/bin/hook.rs"):
            with self.subTest(main):
                self.assertNotIn("windows_subsystem", _read(main))
        for relay in ("src/rust/crates/car-bin/src/launcher.rs", "src/advanced/rust/crates/car-adv-bin/src/hook_launcher.rs"):
            with self.subTest(relay):
                self.assertIn("SystemStarter.start_listed(", _read(relay))
                self.assertNotIn("Command::new", _read(relay))


# What a program at the end of a chain asks of its console, written where the test can read it.
LEAF = r'''
import ctypes, json, sys
kernel, user = ctypes.windll.kernel32, ctypes.windll.user32
window = kernel.GetConsoleWindow()
with open(sys.argv[1], "a", encoding="utf-8") as answers:
    answers.write(json.dumps({"chain": sys.argv[2], "console": bool(kernel.GetConsoleCP()),
                              "console_window": bool(window),
                              "visible": bool(window and user.IsWindowVisible(window))}) + "\n")
'''
# A console program as codex.exe is, run as `codex queue --help`: it answers for itself, starts a
# program plainly, as codex starts git and its tools, and prints the flags the adapter looks for.
STAND_IN = r'''
import subprocess, sys
python, leaf, answers = %r, %r, %r
sys.argv = [leaf, answers, "codex queue --help, started by the Codex adapter"]
exec(compile(open(leaf, encoding="utf-8").read(), leaf, "exec"), {"__name__": "__main__"})
subprocess.run([python, leaf, answers, "a program codex starts plainly"])
print("--thread --message")
'''
# Constant, as pwsh.run requires; the values arrive as environment variables.
SCRIPT = r'''
$python = $env:CODEX_AUTO_RESUME_ARG_PYTHON
$leaf = $env:CODEX_AUTO_RESUME_ARG_LEAF
$answers = $env:CODEX_AUTO_RESUME_ARG_ANSWERS
& $python $leaf $answers 'python.exe by the call operator, as bootstrap.ps1 and install.ps1 run it'
$line = '"{0}" "{1}" "python.exe by Start-Process -NoNewWindow, as install.ps1 runs codex.exe"' -f $leaf, $answers
Start-Process -FilePath $python -ArgumentList $line -NoNewWindow -Wait
exit 0
'''
DRIVER = r'''
import ctypes, json, os, pathlib, sys
src, work, script, stand_in = sys.argv[1], pathlib.Path(sys.argv[2]), sys.argv[3], sys.argv[4]
sys.path.insert(0, src)
from codex_auto_resume import pwsh
from codex_auto_resume.codex.transport import Backend
kernel = ctypes.windll.kernel32
python = str(pathlib.Path(sys.executable).with_name("python.exe"))
values = {"PYTHON": python, "LEAF": str(work / "leaf.py"), "ANSWERS": str(work / "answers.jsonl")}
done = {"host": {"console": bool(kernel.GetConsoleCP()), "console_window": bool(kernel.GetConsoleWindow())}}
try:
    done["pwsh"] = pwsh.run(pathlib.Path(script).read_text(encoding="utf-8"), values, timeout=60)
except Exception as exc:
    done["pwsh"] = repr(exc)
(work / "queue").write_text(pathlib.Path(stand_in).read_text(encoding="utf-8")
                            % (python, values["LEAF"], values["ANSWERS"]), encoding="utf-8")
os.chdir(work)      # `python.exe queue --help` runs work/queue
try:
    done["queue"] = Backend(work / "codex-home", python)._queue_interface_ok()
except Exception as exc:
    done["queue"] = repr(exc)
(work / "driver.json").write_text(json.dumps(done), encoding="utf-8")
'''


class SetupStartTests(unittest.TestCase):
    """The carrier, its command, and the Dashboard it opens."""

    def setUp(self):
        self.builder = _read("scripts/build/make_setup.py")
        # v0.6.29: the setup program a release ships is cargo's (car-installer), started by rust_release.standard_build.
        self.carrier = _read("src/rust/crates/car-installer/src/bin/car-setup-carrier.rs")
        cargo = _read("scripts/build/rust_release.py")
        self.cargo_build = cargo[cargo.index("def standard_build("):cargo.index("def build(edition")]
        self.no_window = 'NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)' in cargo

    def test_it_is_a_windows_program_the_person_starts(self):
        self.assertIn('\n#![windows_subsystem = "windows"]\n', self.carrier.replace("\r\n", "\n"))
        self.assertEqual(self.carrier.count("windows_subsystem"), 1)
        self.assertIn('"-p", "car-installer", "--bin", "car-setup-carrier"', self.builder)
        # And the built file is read before it is kept: WindowImage takes the Windows subsystem alone.
        self.assertIn("pe = rust_release.WindowImage(image)", self.builder)
        with mock.patch.object(sys, "path", [str(ROOT / "scripts" / "build"), *sys.path]):
            import rust_release
        console = bytearray(1024)
        console[:2], console[60:64] = b"MZ", (64).to_bytes(4, "little")
        console[64:68], console[64 + 92:64 + 94] = b"PE\0\0", (3).to_bytes(2, "little")
        with self.assertRaisesRegex(ValueError, "expected a Windows GUI program"):
            rust_release.WindowImage(bytes(console))

    def test_its_one_start_has_no_window(self):
        install = _read("src/rust/crates/car-installer/src/install.rs")
        self.assertIn("Spawn::install_cmd(folder, args)", install)
        self.assertIn("SystemStarter.launch(spawn)?", install)
        self.assertEqual(install.split("#[cfg(test)]\nmod ")[0].count("Spawn::"), 1)
        # What it asks of the archive's core it asks itself, by a start no window can come of.
        answers = _read("src/rust/crates/car-platform/src/setup/answers.rs")
        self.assertIn("question.ask(&setup::closing)", install)
        self.assertIn("run_tree_until(&spawn, ANSWER_LIMIT, stopped)", answers)
        job = _read("src/rust/crates/car-platform/src/job.rs")
        self.assertIn("SystemStarter.start_listed(&suspended)?", job)
        dashboard = _read("src/rust/crates/car-installer/src/dashboard.rs")
        self.assertIn("Spawn::new(args).with_program_quoted().with_cwd(home)", dashboard)
        self.assertRegex(dashboard, r"SystemStarter\s*\.launch\(start\)")
        start = _read("src/rust/crates/car-installer/src/start.rs")
        # The one-shot agreement is handed its starter, and the window hands it the platform's.
        self.assertNotIn("SystemStarter", start)
        self.assertIn("let mut child = launch(spawn)", start)
        window = _read("src/rust/crates/car-window/src/bootstrap.rs")
        self.assertRegex(window, r"self\.start\.start\(\s*said,[^;]*?\|plan\| \{\s*#\[cfg\(test\)\]\s*if let Some\(stub\) = &self\.stand_in \{"
                                 r"\s*return scratch::launch_stub\(plan, stub\);\s*\}\s*SystemStarter\.launch\(plan\)\s*\}")

    def test_its_build_gets_no_window(self):
        self.assertTrue(self.no_window)
        self.assertNotIn("subprocess", self.builder, "make_setup.py starts nothing but through standard_build")
        self.assertIn("built = rust_release.standard_build(", self.builder)
        self.assertEqual(self.cargo_build.count("subprocess.run("), 1)
        self.assertIn("creationflags=NO_WINDOW)", self.cargo_build)


@unittest.skipUnless(sys.platform == "win32", "Windows consoles")
class LiveChainTests(unittest.TestCase):
    """The real chains, from a host with no console, as the watcher is."""

    def test_under_pythonw_nothing_down_the_chain_gets_a_window(self):
        pythonw = Path(sys.executable).with_name("pythonw.exe")
        if not pythonw.is_file() or not Path(sys.executable).with_name("python.exe").is_file():
            self.skipTest("no pythonw.exe and python.exe beside this interpreter")
        with tempfile.TemporaryDirectory() as folder:
            work = Path(folder)
            for file_name, text in (("leaf.py", LEAF), ("script.ps1", SCRIPT), ("stand_in.py", STAND_IN),
                                    ("driver.py", DRIVER)):
                (work / file_name).write_text(text, encoding="utf-8")
            subprocess.run([str(pythonw), str(work / "driver.py"), str(ROOT / "src"), str(work),
                            str(work / "script.ps1"), str(work / "stand_in.py")],
                           timeout=180, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW)
            done = json.loads((work / "driver.json").read_text(encoding="utf-8"))
            answers = [json.loads(line) for line in
                       (work / "answers.jsonl").read_text(encoding="utf-8").splitlines() if line]
        # The host had no console: the case where a plain start would have opened a window.
        self.assertEqual(done["host"], {"console": False, "console_window": False})
        self.assertEqual(done["pwsh"], 0)
        self.assertIs(done["queue"], True, "the adapter read the stand-in's flags")
        self.assertEqual(len(answers), 4, answers)
        for answer in answers:
            with self.subTest(chain=answer["chain"]):
                # A console, so the program ran as a console program does, and no window for it:
                # not a hidden one, none at all.
                self.assertEqual((answer["console"], answer["console_window"], answer["visible"]),
                                 (True, False, False))



class GuardTests(unittest.TestCase):
    """Which of the classes above start Windows programs, and are held to Windows for it."""

    def test_the_live_chain_is_held_to_windows_and_the_source_readers_are_not(self):
        """A class put in between once took LiveChainTests' decorator for itself: the chain lost its guard, and
        a class that only reads source text gained one it does not need."""
        tree = ast.parse(Path(__file__).read_text(encoding="utf-8"))
        guarded = {}
        for node in tree.body:
            if isinstance(node, ast.ClassDef):
                guarded[node.name] = any("skipUnless" in ast.unparse(decorator) and "win32" in ast.unparse(decorator)
                                         for decorator in node.decorator_list)
        self.assertIs(guarded["LiveChainTests"], True)
        self.assertIs(guarded["SetupStartTests"], False)

if __name__ == "__main__":
    unittest.main()
