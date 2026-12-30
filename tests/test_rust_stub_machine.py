"""The Rust lane's stub runs on a machine of its own (seat corefix, tests/rustdiff/shim.py).

On the Rust core (CODEX_AR_CORE=rust) a test's call of the bridge, the MCP server or the command line is a run of
car-core-stub. The test's stand-ins for `winreg`, the toast, the shortcuts and the default homes are Python patches the
stub cannot see, so without its own machine the stub wrote this PC's registry (a protocol handler pointing at a deleted
scratch home was found on 2026-11-30) and could raise a real toast, as test_downgrade's cancel once did from Python
(tests/no_real_toast.py). Held here: what the stub's environment replaces and what it keeps, that a refused toast fails
the running test through no_real_toast, that the lane starts its own servers with the Popen it took before any test
(wiregolden's ProcessRefused refuses the product's starts, not the lane's), and - where the stub is built - that it
makes its private registry where it is told and refuses to run where it cannot.

Nothing here writes the registry, raises a toast or starts the product.
"""
from __future__ import annotations

import importlib.util
import io
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import types
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
RUSTDIFF = ROOT / "tests" / "rustdiff"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def _load(name: str, file: str):
    spec = importlib.util.spec_from_file_location(name, RUSTDIFF / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


shim = _load("rust_stub_machine_shim", "shim.py")
# As install() does where the suite starts: the lane's Popen is taken before any test can patch it.
shim.lane_popen()


class EnvironmentTests(unittest.TestCase):
    REAL = {"APPDATA": shim._APPDATA or "C:\\Users\\ExampleUser\\AppData\\Roaming", "USERPROFILE": "C:\\Users\\ExampleUser",
            "PATH": "C:\\Windows"}

    def test_the_registry_toast_ipc_and_engine_guards_are_always_on(self):
        made = shim.stub_environment(["status"], dict(self.REAL))
        folder = shim._machine_folder()
        self.assertEqual(made["CAR_NO_REAL_REGISTRY"], str(folder / "registry"))
        self.assertEqual(made["CAR_NO_REAL_TOAST"], str(folder / "toasts.txt"))
        self.assertEqual((made["CAR_NO_REAL_IPC"], made["CAR_NO_REAL_ENGINE"]), ("1", "1"))
        self.assertTrue(Path(made["CAR_NO_REAL_REGISTRY"]).is_absolute())

    def test_what_would_be_this_pcs_own_is_a_scratch_folder(self):
        made = shim.stub_environment(["status"], dict(self.REAL, APPDATA=shim._APPDATA))
        folder = str(shim._machine_folder())
        for name in ("CODEX_HOME", "CODEX_AUTO_RESUME_HOME", "APPDATA", "CODEX_AUTO_RESUME_DESKTOP"):
            with self.subTest(name):
                self.assertTrue(made[name].startswith(folder), made[name])
        # The profile itself is the test's: the watcher's object names are made from it, as the Python side's are.
        self.assertEqual((made["USERPROFILE"], made["PATH"]), (self.REAL["USERPROFILE"], self.REAL["PATH"]))

    def test_what_the_test_named_is_kept(self):
        own = {"CODEX_HOME": "D:\\scratch\\codex", "CODEX_AUTO_RESUME_HOME": "D:\\scratch\\home",
               "APPDATA": "D:\\scratch\\roaming", "CODEX_AUTO_RESUME_DESKTOP": "D:\\scratch\\desktop"}
        made = shim.stub_environment(["status"], dict(self.REAL, **own))
        for name, value in own.items():
            with self.subTest(name):
                self.assertEqual(made[name], value)
        plugin = shim.stub_environment(["status"], dict(self.REAL, CODEX_AUTO_RESUME_PLUGIN_HOME="D:\\plugin"))
        self.assertNotIn("CODEX_AUTO_RESUME_HOME", plugin)

    def test_a_home_on_the_command_line_is_the_home(self):
        for arguments in (["--home", "D:\\scratch\\home", "status"], ["--home=D:\\scratch\\home", "status"]):
            with self.subTest(arguments):
                self.assertNotIn("CODEX_AUTO_RESUME_HOME", shim.stub_environment(arguments, dict(self.REAL)))

    def test_an_empty_value_is_no_value(self):
        made = shim.stub_environment(["status"], dict(self.REAL, CODEX_HOME="", APPDATA=""))
        folder = str(shim._machine_folder())
        self.assertTrue(made["CODEX_HOME"].startswith(folder))
        self.assertTrue(made["APPDATA"].startswith(folder))

    def test_the_process_lookups_answer_from_a_stand_in_list_nothing_writes(self):
        """Seat guardfix (after coreharness round 3): the stub never reads this PC's processes - CAR_NO_REAL_PROCESSES
        names the machine folder's processes.txt (no such file: nothing runs) unless the test named a list itself."""
        folder = shim._machine_folder()
        for given in ({}, {"CAR_NO_REAL_PROCESSES": ""}, {"CAR_NO_REAL_PROCESSES": "1"}):
            with self.subTest(given=given):
                made = shim.stub_environment(["status"], dict(self.REAL, **given))
                self.assertEqual(made["CAR_NO_REAL_PROCESSES"], str(folder / "processes.txt"))
        self.assertFalse((folder / "processes.txt").exists())
        own = shim.stub_environment(["status"], dict(self.REAL, CAR_NO_REAL_PROCESSES="D:\\scratch\\processes.txt"))
        self.assertEqual(own["CAR_NO_REAL_PROCESSES"], "D:\\scratch\\processes.txt")


class RefusedToastTests(unittest.TestCase):
    def test_each_refused_toast_is_an_attempt_no_real_toast_fails_the_test_for(self):
        record = shim._machine_folder() / "toasts.txt"
        guard = types.SimpleNamespace(_hits=[])
        start = shim._MACHINE["toasts"]
        try:
            with mock.patch.dict(sys.modules, {"no_real_toast": guard}):
                with open(record, "a", encoding="utf-8") as handle:
                    handle.write("toast\ntoast\n")
                shim._refused_toasts()
                self.assertEqual(guard._hits, [{"where": None, "claimed": False}] * 2)
                shim._refused_toasts()
                self.assertEqual(len(guard._hits), 2, "an attempt is handed on once")
                with open(record, "a", encoding="utf-8") as handle:
                    handle.write("toast\n")
                shim._refused_toasts()
                self.assertEqual(len(guard._hits), 3)
        finally:
            record.unlink(missing_ok=True)
            shim._MACHINE["toasts"] = start

    def test_each_refused_power_action_launch_secret_and_network_reach_fails_the_test_as_a_toast_does(self):
        """Seat guardfix (REVIEW-gate2 NOTE 3): the stub's other refusals (car-platform realworld.rs, the files of
        shim.REAL_WORLD) go to the same failing route as its refused toasts, each once, each said on stderr."""
        guard = types.SimpleNamespace(_hits=[])
        folder = shim._machine_folder()
        files = sorted(shim.REAL_WORLD.values())
        self.assertEqual(files, ["launches.txt", "network.txt", "power.txt", "secrets.txt"])
        start = dict(shim._MACHINE["records"])
        said = io.StringIO()
        try:
            with mock.patch.dict(sys.modules, {"no_real_toast": guard}), mock.patch.object(sys, "stderr", said):
                for name in files:
                    with open(folder / name, "a", encoding="utf-8") as handle:
                        handle.write("%s\tone\n" % name)
                shim._refused_toasts()
                self.assertEqual(guard._hits, [{"where": None, "claimed": False}] * 4)
                shim._refused_toasts()
                self.assertEqual(len(guard._hits), 4, "a refusal is handed on once")
                with open(folder / "launches.txt", "a", encoding="utf-8") as handle:
                    handle.write("start\tC:\\scratch\\home\\app\\bin\\CodexAutoResume.exe run\n")
                shim._refused_toasts()
                self.assertEqual(len(guard._hits), 5)
            for name in files:
                self.assertIn("%s\\tone" % name, said.getvalue())
            self.assertIn("CodexAutoResume.exe run", said.getvalue())
        finally:
            for name in files:
                (folder / name).unlink(missing_ok=True)
            shim._MACHINE["records"] = start

    def test_a_stub_run_hands_its_refusals_on_and_starts_no_thread(self):
        calls, given = [], []

        def started(command, **keywords):
            keywords["stdout"].write(b"out")
            keywords["stderr"].write(b"err")
            process = mock.Mock()
            process.stdin.write.side_effect = given.append
            process.wait.return_value = 4
            return process

        def no_thread(*_args, **_kwargs):
            raise AssertionError("a stub run started a thread")

        with mock.patch.object(shim, "_refused_toasts", lambda: calls.append(True)), \
                mock.patch.object(shim, "lane_popen", return_value=mock.Mock(side_effect=started)) as taken, \
                mock.patch("threading.Thread", no_thread):
            done = shim.run_stub(["bridge", "serve"], b"{}\n")
        self.assertEqual((done.returncode, done.stdout, done.stderr), (4, b"out", b"err"))
        self.assertEqual(given, [b"{}\n"])
        self.assertEqual(calls, [True])
        self.assertEqual(taken.return_value.call_args.kwargs["env"]["CAR_NO_REAL_IPC"], "1")


class LanePopenTests(unittest.TestCase):
    def test_a_test_that_refuses_every_start_refuses_the_products_not_the_lanes(self):
        class Refused(BaseException):
            pass

        def refused(*_args, **_kwargs):
            raise Refused("a test that starts no process")

        # Every stand-alone lane proxy except the app driver owns this hook.
        files = {p for p in RUSTDIFF.glob("*proxy.py") if p.name != "appproxy.py"}
        self.assertTrue({"engineproxy.py", "surfaceproxy.py"} <= {p.name for p in files})
        proxies = [_load("rust_stub_machine_" + p.stem, p.name) for p in sorted(files)]
        real = subprocess.Popen
        with mock.patch.object(subprocess, "Popen", refused):
            self.assertIs(shim.lane_popen(), real)
            for proxy in proxies:
                with self.subTest(proxy.__name__):
                    self.assertIs(proxy._lane_popen(), real)
            with self.assertRaises(Refused):
                subprocess.Popen(["nothing"])


class TaggedPackageTests(unittest.TestCase):
    """A tagged release's package (tests/released.py's `released-<tag>-*` folder) is left the reference: test_released_calls
    runs v0.6.10's in a child that inherits CODEX_AR_CORE, and its worker died when the shim patched it."""

    def test_only_a_released_tags_package_is_left_alone(self):
        folder = Path(tempfile.gettempdir()) / "released-v0.6.10-abc123" / "src" / "codex_auto_resume" / "controlcli.py"
        self.assertTrue(shim.tagged(str(folder)))
        self.assertFalse(shim.tagged(str(ROOT / "src" / "codex_auto_resume" / "controlcli.py")))
        self.assertFalse(shim.tagged(str(Path(tempfile.gettempdir()) / "released-calls-x" / "controlcli.py")))
        self.assertFalse(shim.tagged(None))
        module = types.ModuleType("codex_auto_resume.controlcli")
        module.__file__ = str(folder)
        module.main = lambda argv=None: 0
        original = module.main
        shim.patch(module)
        self.assertIs(module.main, original, "a tagged package's entry point is not sent to Rust")


class ProxyClassNamesTests(unittest.TestCase):
    """The engine proxy's class reads a name it does not have from the reference class (test_conversation_message
    reads the source of Engine._plugged_text), never an instance's: what an engine holds and does is car-engine's."""

    def test_a_class_name_is_the_references_and_an_instances_is_not(self):
        proxy = _load("rust_stub_machine_engineproxy_names", "engineproxy.py")

        class Reference:
            def _plugged_text(self):
                return "the reference's"

        with mock.patch.object(proxy.Engine, "__wrapped__", Reference, create=True):
            self.assertIs(proxy.Engine._plugged_text, Reference._plugged_text)
            with self.assertRaises(AttributeError):
                proxy.Engine._no_such_name
            with self.assertRaises(AttributeError):
                proxy.Engine.__no_such_dunder__
            instance = object.__new__(proxy.Engine)
            with self.assertRaises(AttributeError):
                instance._plugged_text
        self.assertFalse(hasattr(proxy.Engine, "_plugged_text"), "without the reference there is nothing to read")


def _stub() -> Path:
    return shim.executable()


@unittest.skipUnless(_stub().is_file(), "car-core-stub is not built here (cargo build --release in src/rust/)")
class BuiltStubTests(unittest.TestCase):
    def run_stub(self, registry: str):
        with tempfile.TemporaryDirectory(prefix="car-corefix-stub-") as scratch:
            environment = shim.stub_environment(["--home", scratch, "defaults"], dict(os.environ))
            environment["CAR_NO_REAL_REGISTRY"] = registry if registry != "<scratch>" else str(Path(scratch) / "hives")
            done = subprocess.run([str(_stub()), "bridge", "--home", str(Path(scratch) / "home"), "defaults"],
                                  capture_output=True, env=environment, stdin=subprocess.DEVNULL, timeout=120,
                                  creationflags=NO_WINDOW)
            hives = sorted(path.name for path in (Path(scratch) / "hives").glob("*.hive"))
        return done, hives

    def test_the_stub_makes_its_registry_where_it_is_told(self):
        done, hives = self.run_stub("<scratch>")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(len(hives), 2, hives)
        self.assertTrue(hives[0].endswith("-machine.hive") and hives[1].endswith("-user.hive"), hives)

    def test_the_stub_refuses_to_run_where_it_cannot_make_one(self):
        done, hives = self.run_stub("not\\absolute")
        self.assertEqual(done.returncode, 3)
        self.assertEqual(done.stdout, b"")
        self.assertIn(b"the real registry would be next", done.stderr)
        self.assertEqual(hives, [])


if __name__ == "__main__":
    unittest.main()
