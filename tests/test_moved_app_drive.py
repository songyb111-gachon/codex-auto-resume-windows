"""#75: the Codex app moved to another drive is recognized, through the WindowsApps folder Windows itself reports.

Windows moves a Store app to another drive (Settings > Apps > Installed apps > Move) as `D:\\WindowsApps\\<package>`,
keeps a junction at `%ProgramW6432%\\WindowsApps\\<package>`, and names the moved app's processes by their D: path
(QueryFullProcessImageNameW). v0.6.26 matched the package's paths only under `%ProgramW6432%\\WindowsApps`, so the app
read as closed and the pairing failed closed (`desktop_app_unavailable`). The matchers now accept, besides that folder,
the WindowsApps folder(s) Windows' package manager reports for the Codex app's package (win/kernel.py package_roots),
each folder as written and as resolved - and still no WindowsApps folder of any drive that Windows did not name.

Every package folder, process list and junction here is a stand-in or a scratch folder of the test's own.
"""
from __future__ import annotations

import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

_HERE = str(Path(__file__).resolve().parent)
for entry in (str(Path(_HERE).parent / "src"), _HERE):
    if entry not in sys.path:
        sys.path.insert(0, entry)

from codex_auto_resume.codex import pairing  # noqa: E402
from codex_auto_resume.domain.errors import AdapterError  # noqa: E402
from codex_auto_resume.domain.ids import CODEX_APP_FAMILY  # noqa: E402

PACKAGE = "OpenAI.Codex_26.1201.5006.0_x64__" + pairing.CODEX_APP_PUBLISHER
NATIVE = r"C:\Program Files"
MOVED = "D:\\WindowsApps\\" + PACKAGE
JUNCTION = NATIVE + "\\WindowsApps\\" + PACKAGE


def rows_in(folder):
    """The app's main and its server, both of the package in `folder`, as the inventory lists them."""
    return [{"pid": 10, "parent": 1, "path": folder + r"\app\ChatGPT.exe", "created": 100,
             "family": CODEX_APP_FAMILY},
            {"pid": 11, "parent": 10, "path": folder + r"\app\ChatGPT.exe", "created": 110,
             "family": CODEX_APP_FAMILY},
            {"pid": 20, "parent": 11, "path": folder + r"\app\resources\codex.exe", "created": 200,
             "family": CODEX_APP_FAMILY}]


class MovedCase(unittest.TestCase):
    def setUp(self):
        self.roots = []
        self.asked = []
        for stub in (patch.dict(os.environ, {"ProgramW6432": NATIVE}),
                     patch.object(pairing, "package_roots", side_effect=self.package_roots, create=True)):
            stub.start()
            self.addCleanup(stub.stop)
        pairing.forget_inventory()
        self.addCleanup(pairing.forget_inventory)

    def package_roots(self, family):
        self.asked.append(family)
        if isinstance(self.roots, BaseException):
            raise self.roots
        return list(self.roots)

    def report(self, *roots):
        pairing.forget_inventory()
        self.roots = list(roots)


class MovedAppTests(MovedCase):
    def test_the_moved_app_is_its_main_and_runs_its_server(self):
        self.report(MOVED)
        rows = rows_in(MOVED)
        self.assertEqual([row["pid"] for row in pairing.app_mains(rows)], [10])
        self.assertTrue(pairing.app_running(rows))
        self.assertTrue(pairing.app_running(rows[2:]), "the package's engine alone says the app runs")
        self.assertEqual(pairing.server_engines(rows), frozenset({MOVED + r"\app\resources\codex.exe"}))
        self.assertTrue(pairing._package_app(MOVED + r"\app\ChatGPT.exe"))
        self.assertTrue(pairing._main_slot(MOVED + r"\app\ChatGPT.exe"))
        self.assertTrue(pairing._main_place(MOVED + r"\OpenAI Codex.exe"))
        self.assertFalse(pairing.engine_row({"path": MOVED + r"\app\Codex.exe"}), "the trampoline is still no engine")
        self.assertEqual(self.asked, [CODEX_APP_FAMILY], "one package manager question for the whole pass")

    def test_a_reported_folder_in_another_case_or_with_a_trailing_separator(self):
        self.report(MOVED.lower() + "\\")
        self.assertEqual([row["pid"] for row in pairing.app_mains(rows_in(MOVED))], [10])

    def test_the_default_folder_asks_nothing_of_the_package_manager(self):
        self.report(MOVED)
        rows = rows_in(JUNCTION)
        self.assertEqual([row["pid"] for row in pairing.app_mains(rows)], [10])
        self.assertTrue(pairing.app_running(rows))
        self.assertEqual(self.asked, [], "an app in %ProgramW6432%\\WindowsApps is matched as v0.6.26 matched it")

    def test_a_moved_app_is_followed_without_a_restart(self):
        rows = rows_in(MOVED)
        self.assertEqual(pairing.app_mains(rows), [])
        self.report(MOVED)
        self.assertEqual([row["pid"] for row in pairing.app_mains(rows)], [10])


class StillRefusedTests(MovedCase):
    def refused(self, rows):
        self.assertEqual(pairing.app_mains(rows), [])
        self.assertFalse(pairing.app_running(rows))
        with self.assertRaises(AdapterError):
            pairing.server_engines(rows)

    def test_a_windowsapps_folder_windows_did_not_report(self):
        self.report(MOVED)
        self.refused(rows_in("E:\\WindowsApps\\" + PACKAGE))
        self.refused(rows_in("D:\\Other\\WindowsApps\\" + PACKAGE))

    def test_a_reported_folder_whose_parent_is_not_windowsapps_adds_nothing(self):
        self.report("D:\\Apps\\" + PACKAGE)
        self.refused(rows_in("D:\\Apps\\" + PACKAGE))
        self.refused(rows_in(MOVED))

    def test_a_reported_folder_that_is_no_codex_package_adds_nothing(self):
        for root in ("D:\\WindowsApps\\Other.App_1.0.0.0_x64__abcdefghijklm",
                     "D:\\WindowsApps\\OpenAI.Codex_26.1.0.0_x64__0000000000000", "D:\\WindowsApps", "D:\\", ""):
            with self.subTest(root=root):
                self.report(root)
                self.refused(rows_in(MOVED))

    def test_the_package_manager_failing_is_v0626(self):
        for failure in (AdapterError("windows_required"), OSError("no"), ValueError("odd"), RuntimeError("odd")):
            with self.subTest(failure=type(failure).__name__):
                self.report()
                self.roots = failure
                self.refused(rows_in(MOVED))
                self.assertEqual([row["pid"] for row in pairing.app_mains(rows_in(JUNCTION))], [10])

    def test_another_publisher_and_dot_dot_stay_refused_in_a_reported_folder(self):
        self.report(MOVED)
        other = rows_in("D:\\WindowsApps\\OpenAI.Codex_26.1201.5006.0_x64__0000000000000")
        self.assertEqual(pairing.app_mains(other), [])
        with self.assertRaises(AdapterError):
            pairing.server_engines(other)
        # app_running reads a ChatGPT.exe of any publisher there as running, as v0.6.26 reads one in %ProgramW6432%.
        self.assertEqual(pairing.app_running(other), pairing.app_running(rows_in(
            NATIVE + "\\WindowsApps\\OpenAI.Codex_26.1201.5006.0_x64__0000000000000")))
        self.assertFalse(pairing._package_file(MOVED + r"\app\..\app\ChatGPT.exe"))
        self.assertFalse(pairing._package_app(MOVED + r"\app\..\app\ChatGPT.exe"))
        self.assertFalse(pairing._package_file(MOVED))


class JunctionTests(unittest.TestCase):
    """The package manager names the folder at its registered place (a junction to the moved one): resolved, its
    parent is the moved WindowsApps. A real junction in a scratch folder, and the package's engine found on disk."""

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name).resolve()
        self.native = root / "C"
        self.moved = root / "D" / "WindowsApps" / PACKAGE
        self.engine = self.moved / "app" / "resources" / "codex.exe"
        self.engine.parent.mkdir(parents=True)
        self.engine.write_bytes(b"MZ-package")
        (self.moved / "app" / "ChatGPT.exe").write_bytes(b"MZ-main")
        self.registered = self.native / "WindowsApps" / PACKAGE
        self.registered.parent.mkdir(parents=True)
        try:
            import _winapi
            _winapi.CreateJunction(str(self.moved), str(self.registered))
        except (ImportError, OSError) as error:
            self.skipTest("no junction here: %s" % error)
        self.addCleanup(lambda: os.path.isdir(self.registered) and os.rmdir(self.registered))
        for stub in (patch.dict(os.environ, {"ProgramW6432": str(self.native)}),
                     patch.object(pairing, "package_roots", side_effect=lambda family: [str(self.registered)],
                                  create=True)):
            stub.start()
            self.addCleanup(stub.stop)
        pairing.forget_inventory()
        self.addCleanup(pairing.forget_inventory)

    def test_the_registered_folder_resolved_names_the_moved_one(self):
        rows = rows_in(str(self.moved))
        self.assertEqual([row["pid"] for row in pairing.app_mains(rows)], [10])
        self.assertTrue(pairing.app_running(rows))
        self.assertEqual(pairing.server_engines(rows), frozenset({str(self.engine)}))

    def test_the_package_engine_is_found_with_the_app_closed(self):
        self.assertEqual([os.path.normcase(str(each)) for each in pairing.package_engines()],
                         [os.path.normcase(str(self.engine))])


class ExtensionJunctionTests(unittest.TestCase):
    """Beside #75: the VS Code extension's engine whose `.vscode` folder is a junction to another drive. Windows names
    the process by the junction's target, so `%USERPROFILE%\\.vscode\\extensions` is taken as written and as resolved -
    nothing wider. A real junction in a scratch folder."""

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name).resolve()
        self.profile = root / "profile"
        self.profile.mkdir()
        self.target = root / "E" / "vscode"
        tail = Path("extensions") / "openai.chatgpt-26.1.0-win32-x64" / "bin" / "windows-x86_64" / "codex.exe"
        self.engine = self.target / tail
        self.engine.parent.mkdir(parents=True)
        self.engine.write_bytes(b"MZ-extension")
        self.written = self.profile / ".vscode" / tail
        self.elsewhere = root / "F" / "vscode" / tail
        try:
            import _winapi
            _winapi.CreateJunction(str(self.target), str(self.profile / ".vscode"))
        except (ImportError, OSError) as error:
            self.skipTest("no junction here: %s" % error)
        self.addCleanup(lambda: os.path.isdir(self.profile / ".vscode") and os.rmdir(self.profile / ".vscode"))
        stub = patch.dict(os.environ, {"USERPROFILE": str(self.profile)})
        stub.start()
        self.addCleanup(stub.stop)

    def test_the_engine_as_windows_names_it_is_the_extension_s(self):
        self.assertTrue(pairing._extension_engine(str(self.written)))
        self.assertTrue(pairing._extension_engine(str(self.engine)), "the junction followed")
        self.assertTrue(pairing._extension_engine(str(self.engine).upper()))

    def test_nothing_wider(self):
        self.assertFalse(pairing._extension_engine(str(self.elsewhere)))
        self.assertFalse(pairing._extension_engine(str(self.target / "extensions" / "other.ext-1" / "codex.exe")))
        self.assertFalse(pairing._extension_engine(str(self.target / "extensions" / "openai.chatgpt-1" / "node.exe")))

    def test_the_holder_is_another_session(self):
        rows = [{"pid": 40, "parent": 6, "path": str(self.engine), "created": 400}]
        identity = {"pid": 40, "path": str(self.engine).lower(), "created": 400}
        with patch.object(pairing, "process_identity", return_value=identity):
            self.assertTrue(pairing.session_kind(rows, {"pid": 40, "created": 400}, r"D:\car-no-codex\codex.exe"))


if __name__ == "__main__":
    unittest.main()
