r"""Every place of the standard edition and of its two scripts that starts a program, each with its reason (issue #80).

v0.6.28's update was stopped by Avast's behaviour shield: a new program that nobody knows, started out of the temporary
folder. A shield judges by what a program does, and most of what it minds we can do without. So the starts are a list.
A new one, or an old one that gains a mark (temporary folder, itself again, cmd.exe, PowerShell, policy bypass, a script
that goes to the network, a compiler, WMI; tests/startscan.py), fails here until somebody writes down why it is needed.
A start that is gone leaves the list. None of this is about hiding a start: what is not needed is not done.
"""
from __future__ import annotations

from pathlib import Path
import sys
import unittest

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

import startscan  # noqa: E402
from rustscan import ROOT, Tree  # noqa: E402

TREE = Tree(ROOT)

# "crate file function": (marks, why it starts, what, from which folder)
RUST = {
    # The setup programs. The archive's own one is started by whoever unpacked it, in a new folder under TEMP.
    "car-installer install.rs install_with": (
        "cmd", "the one-file Setup runs the archive's Install.cmd, which people also run by hand, until the native installer does the work"),
    "car-installer install/shortcut.rs change_with": (
        "", "the installed core makes or removes the Desktop shortcut, once, from the last page"),
    "car-installer dashboard.rs start": ("", "the installed Dashboard is opened at the end of an install, where the box says so"),
    "car-installer start.rs Start::program": (
        "", "the setup program of a verified archive, under TEMP, where the Dashboard does not put it in its place itself (car_place::place): the other edition, a version picked again or an older one, one whose layout it does not know, and inside an app installed as a package"),
    "car-platform setup/answers.rs claim": (
        "", "the new core, under TEMP, once before a file moves: a security program that stops it is found out in time"),
    "car-place handed.rs run_handed_after": ("", "the archive's own window program, under TEMP, shows how far the installation is"),
    "car-bin outside.rs by_script": (
        "powershell, start x2", "inside an app installed as a package alone: the archive's install.ps1, which starts the setup program again outside it"),
    "car-bin lib.rs open_dashboard_in": ("", "the installed Dashboard is opened after a handed-over installation that succeeded"),
    "car-bin lib.rs test_double": ("itself", "a stand-in core that only a test names; without that variable nothing starts"),
    # The programs of an installation, each from its own folder.
    "car-bin launcher.rs spawn_for": ("", "the MCP launcher starts this installation's core, for as long as Codex keeps it"),
    "car-bin lib.rs link_main": ("itself", "the link program starts the core beside it, hidden, for one click on a notification"),
    "car-legacy lib.rs run": ("", "a stand-in under an old Python program's name starts the core or the watcher beside it"),
    "car-control host/system.rs detached_launch": ("", "setup and the Dashboard's switch start the installed watcher"),
    "car-watcher api/system.rs SystemLauncher::start_child": ("", "the watcher's host starts its child from its own folder, and again after a crash"),
    "car-watcher api/system.rs SystemLauncher::relaunch": ("", "the watcher starts itself again from the installation when it has to be fresh"),
    "car-watcher cliengine.rs run_through_host": ("", "the command `run` hands over to the installed watcher's host"),
    "car-watcher dashboard.rs open_dashboard": ("", "a click on the icon or a notification opens the installed Dashboard"),
    "car-watcher dashboard.rs open_chat": ("", "a click opens the conversation through Windows' Explorer"),
    "car-surface codex_link.rs open_in_codex": ("", "a click opens a Codex link through Windows' Explorer"),
    "car-window bridge/process.rs Process::program": ("", "the Dashboard's data comes from the installed core, one process while it is open"),
    "car-window app/replacement.rs Follow::start": ("itself", "the Dashboard is replaced by a fresh one of itself after a theme or scale change"),
    "car-window maintenance/worker.rs setup": ("", "Repair runs the installed core's setup, at a click"),
    "car-window maintenance/worker.rs shown": ("", "a folder is shown in Windows' Explorer, at a click"),
    "car-place installed.rs started": (
        "", "while the Dashboard installs: the installed core answers what the archive's would be asked, or its predecessor where that is moved aside, a few times for each update"),
    "car-deploy cores.rs Cores::claim": ("", "the archive core checks ownership once before changing the home"),
    "car-deploy cores.rs Cores::first_start": (
        "", "the new core where it stays, once: a security program that stops it is found out before anything old is gone"),
    "car-deploy cores.rs Cores::start": (
        "", "the archive or installed core, or an older installation's Python setup, once per requested installation step"),
    "car-deploy cores.rs Places::trusted": (
        "", "the selected archive or installed core checks the signature of each candidate engine"),
    "car-deploy windows/dashboard.rs Reopen::open": ("", "the native installer opens the Dashboards it closed again, from the installation"),
    # PowerShell.
    "car-window bootstrap.rs plan": (
        "powershell, start x2", "bootstrap.ps1 of the installation checks, lists and downloads versions, at a click: no program of ours goes to the network"),
    "car-codex compat/refresh.rs run_refresh_typed": ("powershell", "the line of bootstrap.ps1 -Compatibility: the data comes from the network, at a click"),
    "car-codex compat/refresh.rs SystemRunner::run": ("", "runs the line of run_refresh_typed and waits for it"),
    "car-installer remove.rs plan": ("powershell", "names the kept install.ps1 and its switches for an uninstall"),
    "car-installer remove.rs powershell": ("powershell, start x2", "the kept install.ps1 removes the installation until the native one does"),
    "car-platform addremove.rs uninstall_command": ("powershell", "written into Windows' list of programs: the quiet uninstall that Windows itself runs"),
    "car-deploy removal/entry.rs launches": ("powershell", "starts nothing: reads whether a line in Windows' list of programs is one of ours"),
    "car-platform toast/delivery.rs Request::command": (
        "powershell, start x2", "only where Windows says it has no notification class for a program: every other notification is native"),
    "car-platform pwsh.rs run": ("", "the one runner of a constant script; test_rust_structure holds who calls it"),
    # Uninstall: a running program cannot delete itself. Its copy starts nothing to delete the copy: the next watcher clears it.
    "car-platform spawn/removal.rs Temporary::prepare": ("", "the Dashboard's own copy, under TEMP: it removes the folder the Dashboard runs from"),
    # Outside a packaged app's private view of the registry.
    "car-platform ui/desktop.rs outside": ("itself, wmi", "opened from inside a packaged app: the Dashboard or the Setup again, by WMI where the desktop does not answer"),
    "car-platform ui/desktop.rs shell": ("", "the same start by Windows' own desktop, which is asked first"),
    "car-platform wmi.rs create": ("wmi", "the one call of Win32_Process.Create, for the few lines of its three public functions"),
    # Codex.
    "car-codex appserver/mod.rs Protocol::start": ("", "Codex's own app server, asked for limits, conversations and goals"),
    "car-codex schema/ask.rs ran": ("", "Codex writes its protocol's schema, once for each version of it"),
    "car-codex transport/mod.rs Backend::command": ("", "a command of Codex that sends nothing, such as its version"),
    "car-codex transport/mod.rs Backend::send_start": ("", "the send itself: Codex's queue command for one conversation"),
    "car-platform deployment/codex.rs plugin_request": ("", "Codex registers or forgets the plugin, for an installer"),
    # The two callers of CreateProcessW, for every row above.
    "car-platform spawn.rs create_listed": ("", "the one CreateProcessW of every start with streams, for all rows here"),
    "car-platform spawn.rs SystemStarter::start_inheriting_nothing": ("", "the one CreateProcessW of a start that inherits nothing"),
    # In no shipped build: the feature `repeat-probe`.
    "car-platform ui/access/probe/reader.rs Reader::start": ("itself", "tests only: a second process that reads a window's names"),
    "car-platform ui/elsewhere.rs again": ("", "tests only: the test program again, on a desktop nobody sees"),
}

_OUTSIDE = "bypass, powershell, wmi"
BOOTSTRAP = {
    "Invoke-Outside": (_OUTSIDE, "started inside a packaged app: this script again outside its private registry, or Windows would not see what it registers"),
    "Get-OutsideSource": ("run (", "what that run outside executes: the script or program it was asked for"),
    "Get-ProcessTable": ("compile", "three calls of Windows that say whether a packaged app is an ancestor"),
    "Test-ReaderIdle": ("compile", "reads an old ledger with Windows' own SQLite before going down to a version that cannot"),
    "Get-NewestPublishedVersion": ("network", "asks GitHub which version is the newest"),
    "Get-Remote": ("network", "downloads the archive and its checksum"),
    "Invoke-BoundedWebRequest": ("network", "the same request with a limit on its time"),
    "New-DownloadRequest": ("network", "the streamed download, whose progress is shown"),
    "Update-CompatibilityData": ("run $Core, run $Python, temp", "the installed core reads the compatibility data just downloaded"),
    "Confirm-OlderReader": ("run $core, run $publish", "the installed core prepares its state for an older version"),
    "Convert-StateForOlder": ("run $core", "the installed core converts its state for an older version"),
    "Stop-WatcherBeforeConversion": ("run $core", "the installed core stops the watcher before that"),
    "Stop-WatcherBeforeOlder": ("run $core", "the same, for an installer that does not know this watcher"),
    "Invoke-InstalledSetup": ("run $python", "the installed setup, for a repair and for the entry in Windows' list"),
    "(script)": ("run $installer, run $python, start, temp",
                 "the setup program just verified where no Dashboard starts it, the installer of an older archive, and a repair"),
}
INSTALL = {
    "Invoke-Outside": (_OUTSIDE, "started inside a packaged app: this script again outside its private registry"),
    "Get-OutsideSource": ("run (", "what that run outside executes: this script"),
    "Invoke-SetupProgram": ("start, start x2", "this archive's setup program does the installation, or says that this runs inside a packaged app"),
    "Remove-OwnUninstallEntry": ("bypass, powershell", "starts nothing: the line it looks for in Windows' list of programs"),
    "Invoke-Codex": ("start", "Codex registers or forgets the plugin, and its limit of time is kept"),
    "Get-CodexCli": ("run $RuntimeCore", "the installed core says whether the Store's Codex is signed by OpenAI"),
    "Invoke-Setup": ("run $Core", "the installed core sets up, repairs or removes the installation"),
    "Invoke-InstalledEngine": ("run $Python", "the same for an installation that is still Python"),
    "Remove-PurgeRemainder": ("run $temporary", "starts nothing: a block of this script that reads a name"),
    "(script)": ("run $verifier", "an installation's core or this archive's proves whose it is before it is removed"),
}
BATCH = {
    "Install.cmd": ("bypass, chcp, powershell", "what a person runs by hand: install.ps1 with UTF-8 in the console"),
    "Uninstall.cmd": ("bypass, chcp, powershell", "what a person runs by hand to remove it, the same way"),
}


def text(*parts) -> str:
    return ROOT.joinpath(*parts).read_text(encoding="utf-8")


def batches() -> dict:
    return {name: startscan.batch_starts(text("src", "setup", "python", name)) for name in ("Install.cmd", "Uninstall.cmd")}


class StartsTests(unittest.TestCase):
    maxDiff = None

    def assertSame(self, found, listed):
        self.assertEqual(startscan.differences(found, listed), [])

    def test_every_start_of_the_programs_is_on_the_list(self):
        self.assertSame(startscan.rust_starts(TREE, "standard"), RUST)

    def test_every_start_of_the_scripts_is_on_the_list(self):
        self.assertSame(startscan.script_starts(text("scripts", "bootstrap.ps1")), BOOTSTRAP)
        self.assertSame(startscan.script_starts(text("src", "setup", "rust", "install.ps1")), INSTALL)
        self.assertSame(batches(), BATCH)

    def test_the_uninstallers_copy_is_cleared_by_the_watcher_and_by_no_program_started_for_it(self):
        started = [place for place in startscan.rust_starts(TREE, "standard", {"car-platform"}) if "removal" in place]
        self.assertEqual(started, ["car-platform spawn/removal.rs Temporary::prepare"])
        sweep = TREE.read("src/rust/crates/car-watcher/src/setaside.rs")
        body = sweep[sweep.index("pub fn sweep_at_start("):]
        self.assertIn("car_platform::spawn::removal::clear_left();", body[:body.index("\n}\n")])


class ShownToFail(unittest.TestCase):
    """What each check is there for, put in and found."""

    FILE = "src/rust/crates/car-watcher/src/dashboard.rs"

    def findings(self, added: str) -> list[str]:
        tree = Tree(ROOT, overrides={self.FILE: TREE.read(self.FILE) + added}, base=TREE)
        return self.compared(tree)

    def compared(self, tree) -> list[str]:
        listed = {place: row for place, row in RUST.items() if place.startswith("car-watcher ")}
        return startscan.differences(startscan.rust_starts(tree, "standard", {"car-watcher"}), listed)

    def test_a_new_start_of_each_shape(self):
        for body, mark in (
                ('let p = std::env::temp_dir().join("x.exe"); Spawn::new([p.to_str().unwrap()]);', "temp"),
                ('let p = std::env::current_exe().unwrap(); Spawn::new([p.to_str().unwrap()]);', "itself"),
                ('let line = car_platform::pwsh::argv("p", s, car_platform::pwsh::Run::File("x", &[]));', "powershell"),
                ('car_platform::wmi::watcher(home, line, 1.0);', "wmi"),
                ('Spawn::install_cmd(folder, &[]);', "cmd"),
                (r'Spawn::new([r"C:\Windows\System32\cmd.exe", "/c", "x"]);', "cmd"),
                ('Spawn::new(["a.exe"]);', "no mark")):
            with self.subTest(mark=mark):
                found = self.findings("\nfn sneak() { %s }\n" % body)
                self.assertEqual(len(found), 1, found)
                self.assertIn("car-watcher dashboard.rs sneak starts a program (%s)" % mark, found[0])

    def test_a_test_item_is_no_start_of_the_product(self):
        self.assertEqual(self.findings("\n#[cfg(test)]\nmod t { fn a() { Spawn::new([\"a.exe\"]); } }\n"), [])

    def test_a_listed_start_that_gains_a_mark_or_a_second_start(self):
        source = TREE.read(self.FILE)
        at = source.index("{", source.index("pub fn open_dashboard("))
        while source[at:at + 2] != "{\n":
            at = source.index("{", at + 1)
        for body, mark in (("let _ = std::env::temp_dir();", "temp"), ('Spawn::new(["a.exe"]);', "start x2")):
            tree = Tree(ROOT, overrides={self.FILE: source[:at + 1] + body + source[at + 1:]}, base=TREE)
            found = self.compared(tree)
            self.assertEqual(found, ["car-watcher dashboard.rs open_dashboard carries the marks (%s), the list says (): write why it "
                                     "needs them" % mark])

    def test_a_row_without_its_start_or_its_reason(self):
        found = {"a": frozenset(), "b": frozenset()}
        self.assertEqual(startscan.differences(found, {"a": ("", "because"), "b": ("", "one start that is needed here"),
                                                       "c": ("", "one start that is needed here")}),
                         ["c starts nothing now: take its row off the list", "a has no reason on the list"])

    def test_a_new_start_in_a_script(self):
        script = text("scripts", "bootstrap.ps1").replace("\r\n", "\n")
        for line, mark in (("Start-Process $x", "start"), ("& $x", "run $x"), ("Invoke-WebRequest -Uri $u", "network"),
                           ("Add-Type -TypeDefinition $x", "compile"), ("powershell.exe -ExecutionPolicy Bypass -File $x", "bypass, powershell"),
                           ("Invoke-CimMethod -ClassName Win32_Process -MethodName Create", "wmi"), ("iex $x", "encoded")):
            with self.subTest(line=line):
                found = startscan.differences(startscan.script_starts(script + "\nfunction Get-New {\n    %s\n}\n" % line), BOOTSTRAP)
                self.assertEqual(len(found), 1, found)
                self.assertIn("Get-New starts a program (%s)" % mark, found[0])
        self.assertEqual(startscan.script_starts("# Start-Process x\n<#\n& $x\n#>\nAdd-Type -AssemblyName X\n"), {})
        self.assertEqual(startscan.batch_starts("rem a.exe\n\"%SystemRoot%\\System32\\ping.exe\" x\n"), {"ping"})


if __name__ == "__main__":
    unittest.main()
